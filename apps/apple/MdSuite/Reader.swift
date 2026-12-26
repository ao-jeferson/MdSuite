import SwiftUI
import UniformTypeIdentifiers

/// The open document and folder, shared by the iPhone, iPad, and Mac windows.
@MainActor @Observable final class Reader {
    struct OpenFile {
        let url: URL
        let document: Document
        let modified: Date?
        /// Stays the same when the file is reloaded, to keep the reading position.
        let id: UUID
    }

    private nonisolated static let maxBytes = 64 * 1024 * 1024
    private static let types: [UTType] =
        Library.extensions.compactMap { UTType(filenameExtension: $0) } + [.plainText]

    private(set) var file: OpenFile?
    private(set) var library: Library?
    /// The top-level block to scroll to.
    var target: Int?
    var message: String?
    var isPicking = false
    private(set) var pickedTypes: [UTType] = []
    @ObservationIgnored private var lastRequest = 0

    func pick(folder: Bool) {
        pickedTypes = folder ? [.folder] : Self.types
        isPicking = true
    }

    func open(_ url: URL, section: String? = nil) {
        lastRequest += 1
        let request = lastRequest
        Task {
            if Self.isFolder(url) {
                let opened = await Library.open(url)
                guard request == lastRequest else { return }
                library = opened
                if let first = opened.firstDocument { open(first) }
                return
            }
            do {
                let (document, modified) = try await Self.load(url)
                guard request == lastRequest else { return }
                file = OpenFile(url: url, document: document, modified: modified, id: UUID())
                target = nil
                if let section { go(to: section) }
            } catch {
                message = error.localizedDescription
            }
        }
    }

    /// Pick up edits made in another program.
    func reloadIfChanged() async {
        guard let current = file, let modified = Self.modified(current.url),
            modified != current.modified,
            let (document, loaded) = try? await Self.load(current.url),
            file?.id == current.id
        else { return }
        file = OpenFile(url: current.url, document: document, modified: loaded, id: current.id)
    }

    /// A document can send the person to a heading, another document, the
    /// browser, or mail, and nothing else: it must not be able to open other apps.
    func follow(_ url: URL) -> OpenURLAction.Result {
        let section = url.fragment(percentEncoded: false)
        switch url.scheme?.lowercased() {
        case "http", "https", "mailto":
            return .systemAction
        case nil where url.host() == nil && url.path().isEmpty:
            go(to: section ?? "")
        case nil where url.host() == nil:
            if let document = document(at: url.path(percentEncoded: false)) {
                open(document, section: section)
            } else {
                fallthrough
            }
        default:
            message = String(localized: "The reader cannot open this link: \(url.absoluteString)")
        }
        return .handled
    }

    private func go(to section: String) {
        if let entry = file?.document.outline.first(where: { $0.heading.id == section }) {
            target = entry.block
        } else {
            message = String(localized: "Section not found: \(section)")
        }
    }

    private func document(at path: String) -> URL? {
        guard let file else { return nil }
        let url = URL(filePath: path, relativeTo: file.url.deletingLastPathComponent())
            .standardizedFileURL
        guard Library.extensions.contains(url.pathExtension.lowercased()) else { return nil }
        if let entry = library?.files.first(where: { $0.url.standardizedFileURL == url }) {
            return entry.url
        }
        #if os(macOS)
        return FileManager.default.fileExists(atPath: url.path(percentEncoded: false)) ? url : nil
        #else
        // iOS lets the app read only what is inside the opened folder.
        return nil
        #endif
    }

    private static func isFolder(_ url: URL) -> Bool {
        url.hasDirectoryPath
            || (try? url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true
    }

    private nonisolated static func modified(_ url: URL) -> Date? {
        let path = url.path(percentEncoded: false)
        return try? FileManager.default.attributesOfItem(atPath: path)[.modificationDate] as? Date
    }

    @concurrent private nonisolated static func load(_ url: URL) async throws -> (Document, Date?) {
        let isScoped = url.startAccessingSecurityScopedResource()
        defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
        let modified = Self.modified(url)
        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        guard size <= maxBytes else { throw CocoaError(.fileReadTooLarge) }
        return (try Document.parse(Data(contentsOf: url)), modified)
    }
}

extension View {
    /// The ways to open a file that work the same on every Apple system.
    func opensFiles(with reader: Reader) -> some View {
        modifier(OpensFiles(reader: reader))
    }
}

private struct OpensFiles: ViewModifier {
    @Bindable var reader: Reader

    func body(content: Content) -> some View {
        content
            .fileImporter(isPresented: $reader.isPicking, allowedContentTypes: reader.pickedTypes) {
                switch $0 {
                case .success(let url): reader.open(url)
                case .failure(let error): reader.message = error.localizedDescription
                }
            }
            .onOpenURL { reader.open($0) }
            .dropDestination(for: URL.self) { urls, _ in
                guard let url = urls.first, url.isFileURL else { return false }
                reader.open(url)
                return true
            }
            .alert(
                reader.message ?? "",
                isPresented: Binding(
                    get: { reader.message != nil }, set: { if !$0 { reader.message = nil } })
            ) {}
            #if DEBUG
            .task {
                // Lets a test open a file: simctl launch <device> <app> -open <path>
                if let path = UserDefaults.standard.string(forKey: "open") {
                    reader.open(URL(fileURLWithPath: path))
                }
            }
            #endif
    }
}
