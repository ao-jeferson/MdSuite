import SwiftUI
import UniformTypeIdentifiers

struct ReaderView: View {
    private struct OpenFile {
        let name: String
        let document: Document
        let id = UUID()
    }

    private nonisolated static let maxBytes = 64 * 1024 * 1024
    private static let types: [UTType] =
        ["md", "markdown", "mdown", "mkd"].compactMap { UTType(filenameExtension: $0) } + [.plainText]

    @State private var file: OpenFile?
    @State private var isPicking = false
    @State private var isShowingOutline = false
    @State private var target: Int?
    @State private var message: String?

    var body: some View {
        NavigationStack {
            content
                .navigationTitle(file?.name ?? "MdSuite")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Open", systemImage: "folder") { isPicking = true }
                    }
                    if let file, !file.document.outline.isEmpty {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Outline", systemImage: "list.bullet") { isShowingOutline = true }
                        }
                    }
                }
        }
        .fileImporter(isPresented: $isPicking, allowedContentTypes: Self.types) { result in
            switch result {
            case .success(let url): open(url)
            case .failure(let error): message = error.localizedDescription
            }
        }
        .onOpenURL(perform: open)
        .sheet(isPresented: $isShowingOutline) { outline }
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
                Button("Open") { isPicking = true }.buttonStyle(.borderedProminent)
            }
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
        default:
            message = String(localized: "The reader cannot open this link: \(url.absoluteString)")
            return .handled
        }
    }

    private func open(_ url: URL) {
        Task {
            do {
                let document = try await Self.load(url)
                file = OpenFile(name: url.lastPathComponent, document: document)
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
