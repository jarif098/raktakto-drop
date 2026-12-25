import CoreImage.CIFilterBuiltins
import SwiftUI

struct QrPairingView: View {
    let uri: String
    let pin: String
    let endpointLabel: String

    private let context = CIContext()
    private let filter = CIFilter.qrCodeGenerator()

    var body: some View {
        VStack(spacing: 12) {
            if let img = renderQR(uri) {
                Image(uiImage: img)
                    .interpolation(.none)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 200, height: 200)
                    .padding(10)
                    .background(Color.white)
                    .cornerRadius(10)
            }
            Text(endpointLabel)
                .font(.caption.monospaced())
                .foregroundColor(Color(white: 0.63))
            Text(pin)
                .font(.title2.bold().monospaced())
                .tracking(4)
                .foregroundColor(.white)
        }
        .frame(maxWidth: .infinity)
        .padding(16)
        .background(Color(red: 0.059, green: 0.059, blue: 0.067))
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color(white: 0.16), lineWidth: 1))
        .cornerRadius(12)
    }

    private func renderQR(_ str: String) -> UIImage? {
        filter.message = Data(str.utf8)
        guard let output = filter.outputImage,
              let cg = context.createCGImage(output, from: output.extent)
        else { return nil }
        return UIImage(cgImage: cg)
    }
}
