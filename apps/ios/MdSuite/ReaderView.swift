import SwiftUI
import UniformTypeIdentifiers

struct ReaderView: View {
    private struct OpenFile {
        let url: URL
        let document: Document
        let id = UUID()
    }

    private nonisolated static let maxBytes = 64 * 1024 * 1024
    private static let types: [UTType] =
        Library.extensions.compactMap { UTType(filenameExtension: $0) } + [.plainText]

    @State private var file: OpenFile?
    @State private var library: Library?
    @State private var isPicking = false
    @State private var isPickingFolder = false
    @State private var isShowingFiles = false
    @State private var filter = ""
    @State private var isShowingOutline = false
    @State private var target: Int?
    @State private var message: String?

    var body: some View {
        NavigationStack {
            content
                .navigationTitle(file?.url.lastPathComponent ?? "MdSuite")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Menu("Open", systemImage: "folder") {
                            Button("Open file", systemImage: "doc") { pick(folder: false) }
                            Button("Open folder", systemImage: "folder") { pick(folder: true) }
                        }
                    }
                    if library != nil {
                        ToolbarItem(placement: .topBarLeading) {
                            Button("Files", systemImage: "sidebar.left") { isShowingFiles = true }
                        }
                    }
                    if let file, !file.document.outline.isEmpty {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Outline", systemImage: "list.bullet") { isShowingOutline = true }
                        }
                    }
                }
        }
        .fileImporter(
            isPresented: $isPicking, allowedContentTypes: isPickingFolder ? [.folder] : Self.types
        ) { result in
            switch result {
            case .success(let url): open(url)
            case .failure(let error): message = error.localizedDescription
            }
        }
        .onOpenURL(perform: open)
        .dropDestination(for: URL.self) { urls, _ in
            guard let url = urls.first else { return false }
            open(url)
            return true
        }
        .sheet(isPresented: $isShowingOutline) { outline }
        .sheet(isPresented: $isShowingFiles) { files }
        .alert(
            message ?? "",
            isPresented: Binding(get: { message != nil }, set: { if !$0 { message = nil } })
        ) {}
        #if DEBUG
        .task {
            // Lets a test open a file: simctl launch <device> <app> -open <path>
            if let path = UserDefaults.standard.string(forKey: "open") {
                open(URL(fileURLWithPath: path))
            }
        }
        #endif
    }

    @ViewBuilder private var content: some View {
        if let file {
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 14) {
                        ForEach(file.document.blocks.indices, id: \.self) { index in
                            BlockView(block: file.document.blocks[index]).id(index)
                        }
                    }
                    .textSelection(.enabled)
                    .frame(maxWidth: 760, alignment: .leading)
                    .padding()
                    .frame(maxWidth: .infinity)
                }
                .onChange(of: target) { _, block in
                    guard let block else { return }
                    withAnimation { proxy.scrollTo(block, anchor: .top) }
                    target = nil
                }
            }
            .id(file.id)
            .environment(\.openURL, OpenURLAction(handler: follow))
        } else {
            ContentUnavailableView {
                Label("Open a Markdown file", systemImage: "doc.text")
            } actions: {
                Button("Open file") { pick(folder: false) }.buttonStyle(.borderedProminent)
                Button("Open folder") { pick(folder: true) }
            }
        }
    }

    private var files: some View {
        NavigationStack {
            let matches = (library?.files ?? []).filter {
                filter.isEmpty || $0.url.lastPathComponent.localizedCaseInsensitiveContains(filter)
            }
            SwiftUI.List(matches) { entry in
                Button {
                    open(entry.url)
                    isShowingFiles = false
                } label: {
                    VStack(alignment: .leading) {
                        Text(verbatim: entry.url.lastPathComponent)
                            .fontWeight(entry.url == file?.url ? .semibold : .regular)
                        if !entry.folder.isEmpty {
                            Text(verbatim: entry.folder).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
                .foregroundStyle(.primary)
            }
            .overlay {
                if library?.files.isEmpty == true {
                    ContentUnavailableView("No Markdown files in this folder", systemImage: "folder")
                }
            }
            .searchable(text: $filter, prompt: "Filter by name")
            .navigationTitle(library?.folder.lastPathComponent ?? "")
            .navigationBarTitleDisplayMode(.inline)
        }
    }

    private var outline: some View {
        NavigationStack {
            let entries = file?.document.outline ?? []
            SwiftUI.List(entries.indices, id: \.self) { index in
                Button(entries[index].heading.text) {
                    target = entries[index].block
                    isShowingOutline = false
                }
                .foregroundStyle(.primary)
                .padding(.leading, CGFloat(entries[index].heading.level - 1) * 14)
            }
            .navigationTitle("Outline")
            .navigationBarTitleDisplayMode(.inline)
        }
        .presentationDetents([.medium, .large])
    }

    /// A document can send the person to a heading, the browser, or mail, and
    /// nothing else: it must not be able to open other apps.
    private func follow(_ url: URL) -> OpenURLAction.Result {
        switch url.scheme?.lowercased() {
        case "http", "https", "mailto":
            return .systemAction
        case nil where url.path().isEmpty:
            let id = url.fragment(percentEncoded: false) ?? ""
            if let entry = file?.document.outline.first(where: { $0.heading.id == id }) {
                target = entry.block
            } else {
                message = String(localized: "Section not found: \(id)")
            }
            return .handled
        case nil:
            // Links between documents work when their folder is open.
            let path = url.path(percentEncoded: false)
            if let base = file?.url.deletingLastPathComponent(),
                let entry = library?.files.first(where: {
                    $0.url.standardizedFileURL == base.appending(path: path).standardizedFileURL
                })
            {
                open(entry.url)
                return .handled
            }
            fallthrough
        default:
            message = String(localized: "The reader cannot open this link: \(url.absoluteString)")
            return .handled
        }
    }

    private func pick(folder: Bool) {
        isPickingFolder = folder
        isPicking = true
    }

    private func open(_ url: URL) {
        Task {
            if url.hasDirectoryPath {
                let opened = await Library.open(url)
                library = opened
                filter = ""
                if let first = opened.firstDocument { open(first) } else { isShowingFiles = true }
                return
            }
            do {
                let document = try await Self.load(url)
                file = OpenFile(url: url, document: document)
            } catch {
                message = error.localizedDescription
            }
        }
    }

    @concurrent private static func load(_ url: URL) async throws -> Document {
        let isScoped = url.startAccessingSecurityScopedResource()
        defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        guard size <= maxBytes else { throw CocoaError(.fileReadTooLarge) }
        return try Document.parse(Data(contentsOf: url))
    }
}
