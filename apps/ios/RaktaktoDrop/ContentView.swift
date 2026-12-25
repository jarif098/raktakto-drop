import SwiftUI
import UniformTypeIdentifiers

private let carbonCanvas = Color(red: 0.024, green: 0.024, blue: 0.024)
private let carbonSurface = Color(red: 0.059, green: 0.059, blue: 0.067)
private let carbonLine = Color(red: 0.157, green: 0.157, blue: 0.180)
private let signalRed = Color(red: 0.863, green: 0.118, blue: 0.157)

struct ContentView: View {
    @EnvironmentObject var core: RaktaktoCoreBridge
    @State private var textInput = ""
    @State private var showFileImporter = false
    @State private var privateText = ""
    @State private var selectedPeers: Set<String> = []
    @State private var manualIp = ""
    @State private var manualPin = ""
    @State private var showQr = true

    var body: some View {
        TabView {
            universalTab
                .tabItem { Label("Universal", systemImage: "globe") }
            privateTab
                .tabItem { Label("Private", systemImage: "lock.fill") }
            devicesTab
                .tabItem { Label("Devices", systemImage: "laptopcomputer.and.iphone") }
            historyTab
                .tabItem { Label("History", systemImage: "clock.arrow.circlepath") }
            settingsTab
                .tabItem { Label("Settings", systemImage: "slider.horizontal.3") }
        }
        .tint(signalRed)
        .fileImporter(
            isPresented: $showFileImporter,
            allowedContentTypes: [.item],
            allowsMultipleSelection: true
        ) { result in
            if case .success(let urls) = result {
                let paths = urls.compactMap { url -> String? in
                    _ = url.startAccessingSecurityScopedResource()
                    return url.path
                }
                if !paths.isEmpty { core.dropUniversalPaths(paths) }
            }
        }
        .alert(item: Binding(
            get: { core.pendingPairs.first },
            set: { _ in }
        )) { req in
            Alert(
                title: Text("Pair with \(req.device_name)?"),
                message: Text("Code: \(req.verification_code)\nFP: \(req.short_fingerprint)"),
                primaryButton: .default(Text("Trust")) {
                    core.respondPair(req.request_id, accept: true)
                },
                secondaryButton: .destructive(Text("Deny")) {
                    core.respondPair(req.request_id, accept: false)
                }
            )
        }
    }

    private var universalTab: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 14) {
                    VStack(alignment: .leading, spacing: 0) {
                        VStack(alignment: .leading, spacing: 12) {
                            HStack(spacing: 6) {
                                Rectangle().fill(signalRed).frame(width: 12, height: 2)
                                Text("UNIVERSAL DROP")
                                    .font(.caption2.bold().monospaced())
                                    .foregroundColor(.gray)
                            }
                            Text("Drop anything.\nIt's everywhere.")
                                .font(.title2.bold())
                                .foregroundColor(.white)
                            HStack(spacing: 8) {
                                Button("Files") { showFileImporter = true }
                                    .buttonStyle(.borderedProminent)
                                    .tint(signalRed)
                                Button("Paste") {
                                    if let s = UIPasteboard.general.string, !s.isEmpty {
                                        core.dropUniversalText(s)
                                    }
                                }
                                .buttonStyle(.bordered)
                            }
                        }
                        .padding(16)

                        Divider().background(carbonLine)

                        HStack(spacing: 8) {
                            Text(">").font(.body.bold().monospaced()).foregroundColor(signalRed)
                            TextField("Drop text, code, or link...", text: $textInput)
                                .textFieldStyle(.plain)
                                .foregroundColor(.white)
                            Button("Drop") {
                                guard !textInput.isEmpty else { return }
                                core.dropUniversalText(textInput)
                                textInput = ""
                            }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.small)
                            .tint(signalRed)
                            .disabled(textInput.isEmpty)
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)
                        .background(carbonCanvas)
                    }
                    .background(carbonSurface)
                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(carbonLine, lineWidth: 1))
                    .cornerRadius(12)

                    if core.feed.isEmpty {
                        VStack(spacing: 4) {
                            Text("Nothing in the feed yet")
                                .font(.subheadline.weight(.semibold))
                                .foregroundColor(.gray)
                            Text("Pair another device to sync drops over Wi-Fi.")
                                .font(.caption)
                                .foregroundColor(Color(white: 0.42))
                        }
                        .padding(.vertical, 36)
                    } else {
                        ForEach(core.feed) { item in
                            VStack(alignment: .leading, spacing: 6) {
                                HStack {
                                    Text(item.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                                    Spacer()
                                    Text(ByteCountFormatter.string(fromByteCount: Int64(item.total_size), countStyle: .file))
                                        .font(.caption2.monospaced())
                                        .foregroundColor(.gray)
                                }
                                Text("\(item.sender_name) (\(item.sender_os))")
                                    .font(.caption.monospaced())
                                    .foregroundColor(.gray)
                                if let txt = item.text_content {
                                    Text(txt).font(.footnote).foregroundColor(.secondary).lineLimit(3)
                                }
                                HStack {
                                    if item.kind == "text" || item.kind == "url" {
                                        Button("Copy") {
                                            UIPasteboard.general.string = item.text_content ?? item.title
                                        }.buttonStyle(.bordered).controlSize(.small)
                                    } else if !item.available_locally {
                                        Button("Save") {
                                            core.downloadUniversalItem(item.id)
                                        }.buttonStyle(.borderedProminent).controlSize(.small).tint(signalRed)
                                    }
                                    Spacer()
                                    Button(role: .destructive) {
                                        core.deleteUniversalItem(item.id)
                                    } label: { Image(systemName: "trash") }
                                }
                            }
                            .padding(12)
                            .background(carbonSurface)
                            .overlay(RoundedRectangle(cornerRadius: 10).stroke(carbonLine, lineWidth: 1))
                            .cornerRadius(10)
                        }
                    }
                }
                .padding()
            }
            .background(carbonCanvas)
            .navigationTitle("Raktakto Drop")
        }
    }

    private var privateTab: some View {
        NavigationStack {
            List {
                if !core.pendingOffers.isEmpty {
                    Section("Incoming Requests") {
                        ForEach(core.pendingOffers) { offer in
                            VStack(alignment: .leading, spacing: 8) {
                                Text(offer.title).font(.headline)
                                Text("\(offer.sender_name)").font(.caption).foregroundColor(.gray)
                                HStack {
                                    Button("Accept") {
                                        core.respondPrivateOffer(offer.transfer_id, accept: true)
                                    }.buttonStyle(.borderedProminent).tint(signalRed)
                                    Button("Decline", role: .destructive) {
                                        core.respondPrivateOffer(offer.transfer_id, accept: false)
                                    }.buttonStyle(.bordered)
                                }
                            }
                        }
                    }
                }

                Section("Recipients") {
                    ForEach(core.devices.filter { $0.trusted && $0.status == "connected" }) { dev in
                        HStack {
                            Text(dev.name)
                            Spacer()
                            if selectedPeers.contains(dev.device_id) {
                                Image(systemName: "checkmark.square.fill").foregroundColor(signalRed)
                            }
                        }
                        .contentShape(Rectangle())
                        .onTapGesture {
                            if selectedPeers.contains(dev.device_id) {
                                selectedPeers.remove(dev.device_id)
                            } else {
                                selectedPeers.insert(dev.device_id)
                            }
                        }
                    }
                }

                Section("Private Message") {
                    HStack {
                        TextField("Private message...", text: $privateText)
                        Button("Send") {
                            guard !selectedPeers.isEmpty, !privateText.isEmpty else { return }
                            core.sendPrivateText(peerIds: Array(selectedPeers), text: privateText)
                            privateText = ""
                        }.disabled(selectedPeers.isEmpty || privateText.isEmpty)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(carbonCanvas)
            .navigationTitle("Private Drop")
        }
    }

    private var devicesTab: some View {
        NavigationStack {
            List {
                if let info = core.localInfo {
                    Section("This Device") {
                        Text(info.name).font(.headline)
                        Text("\(info.local_ips.first ?? "127.0.0.1"):\(info.port)")
                            .font(.caption.monospaced())
                            .foregroundColor(.gray)
                        Button(showQr ? "Hide QR" : "Show QR") { showQr.toggle() }
                        if showQr {
                            QrPairingView(
                                uri: info.pairing_uri,
                                pin: info.pairing_pin,
                                endpointLabel: "\(info.local_ips.first ?? "127.0.0.1"):\(info.port)"
                            )
                        }
                    }
                }

                Section("Direct Connect") {
                    TextField("192.168.10.x:47821", text: $manualIp)
                    TextField("PIN", text: $manualPin)
                    Button("Connect & Pair") {
                        core.pairManual(address: manualIp, pin: manualPin.isEmpty ? nil : manualPin)
                        manualIp = ""
                        manualPin = ""
                    }
                    .disabled(manualIp.isEmpty)
                }

                Section("Network Peers") {
                    ForEach(core.devices) { dev in
                        HStack {
                            VStack(alignment: .leading) {
                                Text(dev.name).font(.headline)
                                Text("\(dev.os) · \(dev.status)").font(.caption.monospaced()).foregroundColor(.gray)
                            }
                            Spacer()
                            if dev.trusted {
                                Button("Revoke", role: .destructive) { core.revokeDevice(dev.device_id) }
                            }
                        }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(carbonCanvas)
            .navigationTitle("Devices")
        }
    }

    private var historyTab: some View {
        NavigationStack {
            List(core.history) { h in
                VStack(alignment: .leading, spacing: 3) {
                    Text("\(h.channel.uppercased()) · \(h.title)").font(.subheadline.weight(.semibold))
                    Text("\(h.peer_name) · \(h.status)\(h.blake3_verified ? " · BLAKE3" : "")")
                        .font(.caption.monospaced())
                        .foregroundColor(.gray)
                }
            }
            .scrollContentBackground(.hidden)
            .background(carbonCanvas)
            .navigationTitle("History")
        }
    }

    private var settingsTab: some View {
        NavigationStack {
            Form {
                if let info = core.localInfo {
                    Section("Identity (Ed25519 · BLAKE3)") {
                        Text(info.short_fingerprint).font(.caption.monospaced())
                        Button("Rotate PIN") { core.rotatePin() }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(carbonCanvas)
            .navigationTitle("Settings")
        }
    }
}
