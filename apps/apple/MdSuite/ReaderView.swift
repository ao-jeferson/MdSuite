#if os(iOS)
import SwiftUI

/// The iPhone and iPad window.
struct ReaderView: View {
    @State private var reader = Reader()
    @State private var filter = ""
    @State private var isShowingFiles = false
    @State private var isShowingOutline = false

    var body: some View {
        NavigationStack {
            DocumentView(reader: reader)
                .navigationTitle(reader.file?.url.lastPathComponent ?? "MdSuite")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Menu("Open", systemImage: "folder") {
                            Button("Open file", systemImage: "doc") { reader.pick(folder: false) }
                            Button("Open folder", systemImage: "folder") { reader.pick(folder: true) }
                        }
                    }
                    if reader.library != nil {
                        ToolbarItem(placement: .topBarLeading) {
                            Button("Files", systemImage: "sidebar.left") { isShowingFiles = true }
                        }
                    }
                    if reader.file?.document.outline.isEmpty == false {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Outline", systemImage: "list.bullet") { isShowingOutline = true }
                        }
                    }
                }
        }
        .opensFiles(with: reader)
        .onChange(of: reader.library?.id) {
            filter = ""
            isShowingFiles = reader.library?.files.isEmpty == true
        }
        .sheet(isPresented: $isShowingFiles) { files }
        .sheet(isPresented: $isShowingOutline) {
            NavigationStack {
                OutlineView(reader: reader) { isShowingOutline = false }
                    .navigationTitle("Outline")
                    .navigationBarTitleDisplayMode(.inline)
            }
            .presentationDetents([.medium, .large])
        }
    }

    private var files: some View {
        NavigationStack {
            SwiftUI.List(reader.library?.files(matching: filter) ?? []) { entry in
                Button {
                    reader.open(entry.url)
                    isShowingFiles = false
                } label: {
                    FileRow(entry: entry, isOpen: entry.url == reader.file?.url)
                }
                .foregroundStyle(.primary)
            }
            .overlay {
                if reader.library?.files.isEmpty == true {
                    ContentUnavailableView("No Markdown files in this folder", systemImage: "folder")
                }
            }
            .searchable(text: $filter, prompt: "Filter by name")
            .navigationTitle(reader.library?.folder.lastPathComponent ?? "")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
#endif
