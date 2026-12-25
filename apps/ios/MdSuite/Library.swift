import Foundation

/// The Markdown files of a folder the person opened. Access to the folder
/// lasts as long as this object, so its files can be read at any time.
final class Library: Identifiable {
    struct File: Identifiable, Sendable {
        let url: URL
        /// Folder of the file, relative to the opened folder.
        let folder: String
        var id: URL { url }
    }

    nonisolated static let extensions: Set<String> = ["md", "markdown", "mdown", "mkd", "mkdn"]
    private nonisolated static let maxFiles = 20_000

    let folder: URL
    let files: [File]
    private let isScoped: Bool

    private init(folder: URL, files: [File], isScoped: Bool) {
        self.folder = folder
        self.files = files
        self.isScoped = isScoped
    }

    deinit {
        if isScoped { folder.stopAccessingSecurityScopedResource() }
    }

    static func open(_ folder: URL) async -> Library {
        let isScoped = folder.startAccessingSecurityScopedResource()
        return Library(folder: folder, files: await scan(folder), isScoped: isScoped)
    }

    /// The README nearest the top, or else the first file.
    var firstDocument: URL? {
        let readme = files.first {
            $0.folder.isEmpty && $0.url.lastPathComponent.lowercased().hasPrefix("readme.")
        }
        return (readme ?? files.first)?.url
    }

    @concurrent private static func scan(_ folder: URL) async -> [File] {
        let base = folder.standardizedFileURL.pathComponents.count
        let keys: [URLResourceKey] = [.isRegularFileKey]
        guard let entries = FileManager.default.enumerator(
            at: folder, includingPropertiesForKeys: keys,
            options: [.skipsHiddenFiles, .skipsPackageDescendants])
        else { return [] }
        var files: [File] = []
        while files.count < maxFiles, let url = entries.nextObject() as? URL {
            if url.lastPathComponent == "node_modules" { entries.skipDescendants() }
            guard extensions.contains(url.pathExtension.lowercased()),
                (try? url.resourceValues(forKeys: Set(keys)).isRegularFile) == true
            else { continue }
            let parents = url.standardizedFileURL.pathComponents.dropFirst(base).dropLast()
            files.append(File(url: url, folder: parents.joined(separator: "/")))
        }
        return files.sorted {
            $0.folder == $1.folder
                ? $0.url.lastPathComponent.localizedStandardCompare($1.url.lastPathComponent) == .orderedAscending
                : $0.folder.localizedStandardCompare($1.folder) == .orderedAscending
        }
    }
}
