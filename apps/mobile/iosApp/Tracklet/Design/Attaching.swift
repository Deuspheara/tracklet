@preconcurrency import Shared
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Where a file to attach comes from: the camera, the photos or the files, each by the system's
/// own screen. `onFile` gets its name and what it holds.
struct AttachSheet: View {
    let onFile: (String, KotlinByteArray) -> Void
    let onClose: () -> Void
    @State private var photo: PhotosPickerItem?
    @State private var choosingFile = false
    @State private var shooting = false
    @State private var reading = false
    @State private var unreadable = false

    var body: some View {
        SheetFrame(title: SharedWords.shared.attachTitle, onClose: onClose, detents: [.medium]) {
            List {
                if UIImagePickerController.isSourceTypeAvailable(.camera) {
                    Button(SharedWords.shared.attachTakePhoto, systemImage: "camera") { shooting = true }
                }
                PhotosPicker(selection: $photo, matching: .images) {
                    SwiftUI.Label(SharedWords.shared.attachChoosePhoto, systemImage: "photo")
                }
                Button(SharedWords.shared.attachChooseFile, systemImage: "paperclip") { choosingFile = true }
                if reading { ProgressView() }
                if unreadable { Text(SharedWords.shared.attachUnreadable).foregroundStyle(Palette.danger) }
            }
        }
        .onChange(of: photo) { _, chosen in
            guard let chosen else { return }
            reading = true
            unreadable = false
            Task {
                if let data = try? await chosen.loadTransferable(type: Data.self) {
                    let type = chosen.supportedContentTypes.first
                    give(picture: data, extension: type?.preferredFilenameExtension ?? "jpg")
                } else {
                    cannotRead()
                }
                // So the same photo can be picked again after a failure.
                photo = nil
                reading = false
            }
        }
        .fileImporter(isPresented: $choosingFile, allowedContentTypes: [.item]) { picked in
            guard case .success(let url) = picked else { return }
            let allowed = url.startAccessingSecurityScopedResource()
            defer { if allowed { url.stopAccessingSecurityScopedResource() } }
            if let data = try? Data(contentsOf: url) {
                give(url.lastPathComponent, data)
            } else {
                cannotRead()
            }
        }
        .fullScreenCover(isPresented: $shooting) {
            Camera { image in
                shooting = false
                if let data = image?.jpegData(compressionQuality: 0.9) { give("Photo.jpg", data) }
            }
            .ignoresSafeArea()
        }
    }

    /// A picture in a form the server takes: its own, or else as a JPEG.
    private func give(picture data: Data, extension ending: String) {
        let name = "Image.\(ending)"
        if contentTypeFor(filename: name) != nil {
            give(name, data)
        } else if let jpeg = UIImage(data: data)?.jpegData(compressionQuality: 0.9) {
            give("Image.jpg", jpeg)
        }
    }

    private func cannotRead() {
        unreadable = true
        UIAccessibility.post(notification: .announcement, argument: SharedWords.shared.attachUnreadable)
    }

    private func give(_ name: String, _ data: Data) {
        onFile(name, BridgeKt.bytesOf(data: data))
        onClose()
    }
}

private struct Camera: UIViewControllerRepresentable {
    let taken: (UIImage?) -> Void

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let camera = UIImagePickerController()
        camera.sourceType = .camera
        camera.delegate = context.coordinator
        return camera
    }

    func updateUIViewController(_ controller: UIImagePickerController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator(taken: taken) }

    final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let taken: (UIImage?) -> Void

        init(taken: @escaping (UIImage?) -> Void) { self.taken = taken }

        func imagePickerController(
            _ picker: UIImagePickerController,
            didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
        ) {
            taken(info[.originalImage] as? UIImage)
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { taken(nil) }
    }
}
