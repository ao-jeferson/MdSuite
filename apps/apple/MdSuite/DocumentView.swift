import SwiftUI

struct DocumentView: View {
    let reader: Reader

    var body: some View {
        if let file = reader.file {
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 14) {
                        ForEach(file.document.blocks.indices, id: \.self) { index in
                            BlockView(block: file.document.blocks[index]).id(index)
                        }
                    }
                    .readingFont(.body)
                    .textSelection(.enabled)
                    .frame(maxWidth: 760, alignment: .leading)
                    .padding()
                    .frame(maxWidth: .infinity)
                }
                .onChange(of: reader.target, initial: true) { _, block in
                    guard let block else { return }
                    withAnimation { proxy.scrollTo(block, anchor: .top) }
                    reader.target = nil
                }
            }
            .id(file.id)
            .environment(\.openURL, OpenURLAction(handler: reader.follow))
            #if os(macOS)
            .environment(\.documentFolder, file.url.deletingLastPathComponent())
            #endif
        } else {
            ContentUnavailableView {
                Label("Open a Markdown file", systemImage: "doc.text")
            } actions: {
                Button("Open file") { reader.pick(folder: false) }.buttonStyle(.borderedProminent)
                Button("Open folder") { reader.pick(folder: true) }
            }
        }
    }
}

struct OutlineView: View {
    let reader: Reader
    var selected: () -> Void = {}

    var body: some View {
        let entries = reader.file?.document.outline ?? []
        SwiftUI.List(entries.indices, id: \.self) { index in
            Button(entries[index].heading.text) {
                reader.target = entries[index].block
                selected()
            }
            .buttonStyle(.plain)
            .padding(.leading, CGFloat(entries[index].heading.level - 1) * 14)
        }
    }
}

struct FileRow: View {
    let entry: Library.File
    let isOpen: Bool

    var body: some View {
        VStack(alignment: .leading) {
            Text(verbatim: entry.url.lastPathComponent).fontWeight(isOpen ? .semibold : .regular)
            if !entry.folder.isEmpty {
                Text(verbatim: entry.folder).font(.caption).foregroundStyle(.secondary)
            }
        }
    }
}

extension Library {
    func files(matching filter: String) -> [File] {
        files.filter {
            filter.isEmpty || $0.url.lastPathComponent.localizedCaseInsensitiveContains(filter)
        }
    }
}
