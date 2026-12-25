import Social
import UniformTypeIdentifiers

/// iOS Share Sheet Extension forwarding shared files, images, URLs, and text into Raktakto Drop.
class ShareViewController: SLComposeServiceViewController {
    override func isContentValid() -> Bool { true }

    override func didSelectPost() {
        guard let items = extensionContext?.inputItems as? [NSExtensionItem] else {
            extensionContext?.completeRequest(returningItems: [], completionHandler: nil)
            return
        }

        let groupDir = FileManager.default.containerURL(
            forSecurityApplicationGroupIdentifier: "group.com.raktakto.drop"
        )?.appendingPathComponent("SharedInbox", isDirectory: true)

        if let groupDir {
            try? FileManager.default.createDirectory(at: groupDir, withIntermediateDirectories: true)
            let dispatchGroup = DispatchGroup()
            for item in items {
                for provider in item.attachments ?? [] {
                    dispatchGroup.enter()
                    provider.loadFileRepresentation(forTypeIdentifier: UTType.item.identifier) { url, _ in
                        if let url {
                            let dest = groupDir.appendingPathComponent(url.lastPathComponent)
                            try? FileManager.default.removeItem(at: dest)
                            try? FileManager.default.copyItem(at: url, to: dest)
                        }
                        dispatchGroup.leave()
                    }
                }
            }
            dispatchGroup.notify(queue: .main) {
                self.extensionContext?.completeRequest(returningItems: [], completionHandler: nil)
            }
        } else {
            extensionContext?.completeRequest(returningItems: [], completionHandler: nil)
        }
    }

    override func configurationItems() -> [Any]! { [] }
}
