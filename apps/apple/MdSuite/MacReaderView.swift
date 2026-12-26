#if os(macOS)
import SwiftUI

/// The Mac window: files on the left, the document, and its outline on the right.
struct MacReaderView: View {
    let reader: Reader
    @AppStorage(TextScale.key) private var textScale = 1.0
    @AppStorage("showsOutline") private var showsOutline = true
    @State private var columns = NavigationSplitViewVisibility.detailOnly
    @State private var filter = ""

    var body: some View {
        NavigationSplitView(columnVisibility: $columns) {
            files.navigationSplitViewColumnWidth(min: 180, ideal: 240)
        } detail: {
            DocumentView(reader: reader)
                .environment(\.textScale, textScale)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .toolbar {
                    Button("Open file", systemImage: "doc") { reader.pick(folder: false) }
                    Button("Open folder", systemImage: "folder") { reader.pick(folder: true) }
                    Button("Outline", systemImage: "sidebar.right") { showsOutline.toggle() }
                        .disabled(!hasOutline)
                }
                .inspector(
                    isPresented: Binding(
                        get: { showsOutline && hasOutline }, set: { showsOutline = $0 })
                ) {
                    OutlineView(reader: reader).inspectorColumnWidth(min: 160, ideal: 230)
                }
        }
        .navigationTitle(reader.file?.url.lastPathComponent ?? "MdSuite")
        .opensFiles(with: reader)
        .onChange(of: reader.library?.id) {
            filter = ""
            columns = .all
        }
        .task {
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                await reader.reloadIfChanged()
            }
        }
    }

    private var hasOutline: Bool { reader.file?.document.outline.isEmpty == false }

    @ViewBuilder private var files: some View {
        if let library = reader.library {
            Group {
                if filter.isEmpty {
                    SwiftUI.List(library.tree, children: \.children, selection: selection) { node in
                        Label(
                            node.url.lastPathComponent,
                            systemImage: node.children == nil ? "doc.text" : "folder")
                    }
                } else {
                    SwiftUI.List(library.files(matching: filter), selection: selection) {
                        FileRow(entry: $0, isOpen: false)
                    }
                }
            }
            .overlay {
                if library.files.isEmpty {
                    ContentUnavailableView("No Markdown files in this folder", systemImage: "folder")
                }
            }
            .searchable(text: $filter, placement: .sidebar, prompt: "Filter by name")
        } else {
            ContentUnavailableView {
                Label("Open a folder to list its files", systemImage: "folder")
            } actions: {
                Button("Open folder") { reader.pick(folder: true) }
            }
        }
    }

    private var selection: Binding<URL?> {
        Binding(
            get: { reader.file?.url },
            set: { url in
                // Selecting a folder only highlights it.
                guard let url, url != reader.file?.url,
                    reader.library?.files.contains(where: { $0.url == url }) == true
                else { return }
                reader.open(url)
            })
    }
}
#endif
