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

    /// A folder, or a file when `children` is nil.
    struct Node: Identifiable, Sendable {
        let url: URL
        let children: [Node]?
        var id: URL { url }
    }

    nonisolated static let extensions: Set<String> = ["md", "markdown", "mdown", "mkd", "mkdn"]
    private nonisolated static let maxFiles = 20_000
    private nonisolated static let skipped: Set<String> = ["node_modules", "target", "__pycache__"]

    let folder: URL
    let files: [File]
    /// The same files, arranged by folder.
    let tree: [Node]
    private let isScoped: Bool

    private init(folder: URL, files: [File], tree: [Node], isScoped: Bool) {
        self.folder = folder
        self.files = files
        self.tree = tree
        self.isScoped = isScoped
    }

    deinit {
        if isScoped { folder.stopAccessingSecurityScopedResource() }
    }

    static func open(_ folder: URL) async -> Library {
        let isScoped = folder.startAccessingSecurityScopedResource()
        let (files, tree) = await scan(folder)
        return Library(folder: folder, files: files, tree: tree, isScoped: isScoped)
    }

    /// The README nearest the top, or else the first file.
    var firstDocument: URL? {
        let readme = files.first {
            $0.folder.isEmpty && $0.url.lastPathComponent.lowercased().hasPrefix("readme.")
        }
        return (readme ?? files.first)?.url
    }

    @concurrent private static func scan(_ folder: URL) async -> ([File], [Node]) {
        let base = folder.standardizedFileURL.pathComponents.count
        let keys: [URLResourceKey] = [.isRegularFileKey]
        guard let entries = FileManager.default.enumerator(
            at: folder, includingPropertiesForKeys: keys,
            options: [.skipsHiddenFiles, .skipsPackageDescendants])
        else { return ([], []) }
        var files: [File] = []
        while files.count < maxFiles, let url = entries.nextObject() as? URL {
            if skipped.contains(url.lastPathComponent) { entries.skipDescendants() }
            guard extensions.contains(url.pathExtension.lowercased()),
                (try? url.resourceValues(forKeys: Set(keys)).isRegularFile) == true
            else { continue }
            let parents = url.standardizedFileURL.pathComponents.dropFirst(base).dropLast()
            files.append(File(url: url, folder: parents.joined(separator: "/")))
        }
        files.sort {
            $0.folder == $1.folder
                ? $0.url.lastPathComponent.localizedStandardCompare($1.url.lastPathComponent) == .orderedAscending
                : $0.folder.localizedStandardCompare($1.folder) == .orderedAscending
        }
        let paths = files.map { (file: $0, folders: $0.folder.split(separator: "/").map(String.init)) }
        return (files, nodes(paths[...], in: folder, depth: 0))
    }

    /// Folders first, then files, both already in name order.
    private nonisolated static func nodes(
        _ files: ArraySlice<(file: File, folders: [String])>, in folder: URL, depth: Int
    ) -> [Node] {
        var names: [String] = []
        var inside: [String: [(file: File, folders: [String])]] = [:]
        var here: [Node] = []
        for entry in files {
            guard entry.folders.count > depth else {
                here.append(Node(url: entry.file.url, children: nil))
                continue
            }
            let name = entry.folders[depth]
            if inside[name] == nil { names.append(name) }
            inside[name, default: []].append(entry)
        }
        return names.map { name in
            let url = folder.appending(path: name, directoryHint: .isDirectory)
            return Node(url: url, children: nodes(inside[name]![...], in: url, depth: depth + 1))
        } + here
    }
}
