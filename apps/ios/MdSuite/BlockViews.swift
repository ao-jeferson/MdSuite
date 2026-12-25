import SwiftUI

struct BlocksView: View {
    let blocks: [Block]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(blocks.indices, id: \.self) { BlockView(block: blocks[$0]) }
        }
    }
}

struct BlockView: View {
    let block: Block

    var body: some View {
        switch block {
        case .heading(let heading):
            HeadingView(heading: heading)
        case .paragraph(let content):
            Text(attributed(content))
        case .code(let code):
            CodeView(text: code.text)
        case .html(let source):
            CodeView(text: source)
        case .quote(let blocks):
            BlocksView(blocks: blocks)
                .padding(.leading, 14)
                .overlay(alignment: .leading) {
                    Capsule().fill(.tertiary).frame(width: 3)
                }
        case .list(let list):
            ListView(list: list)
        case .table(let table):
            TableView(table: table)
        case .footnote(let footnote):
            MarkedRow(marker: Text("[\(footnote.label)]"), blocks: footnote.blocks)
                .font(.footnote)
        case .rule:
            Divider().padding(.vertical, 4)
        }
    }
}

private struct HeadingView: View {
    let heading: Heading

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(attributed(heading.content))
                .font(font)
                .bold()
                .accessibilityAddTraits(.isHeader)
            if heading.level <= 2 { Divider() }
        }
        .padding(.top, 8)
    }

    private var font: Font {
        switch heading.level {
        case 1: .title
        case 2: .title2
        case 3: .title3
        default: .headline
        }
    }
}

private struct ListView: View {
    let list: Block.List

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(list.items.indices, id: \.self) { index in
                MarkedRow(marker: marker(index), blocks: list.items[index].blocks)
            }
        }
    }

    private func marker(_ index: Int) -> Text {
        if let checked = list.items[index].checked {
            return Text(Image(systemName: checked ? "checkmark.square" : "square"))
                .accessibilityLabel(checked ? Text("Done") : Text("To do"))
        }
        guard let start = list.start else { return Text(verbatim: "•") }
        return Text(verbatim: "\(start &+ UInt64(index)).")
    }
}

private struct MarkedRow: View {
    let marker: Text
    let blocks: [Block]

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            marker.foregroundStyle(.secondary).monospacedDigit()
            BlocksView(blocks: blocks)
        }
    }
}

private struct CodeView: View {
    let text: String

    var body: some View {
        ScrollView(.horizontal) {
            Text(verbatim: text)
                .font(.system(.callout, design: .monospaced))
                .fixedSize()
                .padding(12)
        }
        .background(.fill.tertiary, in: .rect(cornerRadius: 8))
    }
}

private struct TableView: View {
    let table: Block.Table

    var body: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .topLeading, horizontalSpacing: 20, verticalSpacing: 8) {
                row(table.header).bold()
                ForEach(table.rows.indices, id: \.self) { index in
                    Divider().gridCellUnsizedAxes(.horizontal)
                    row(table.rows[index])
                }
            }
            .padding(.vertical, 4)
        }
    }

    private func row(_ cells: [[Inline]]) -> some View {
        GridRow {
            ForEach(cells.indices, id: \.self) { column in
                Text(attributed(cells[column]))
                    .frame(maxWidth: 280, alignment: alignment(column))
                    .fixedSize(horizontal: false, vertical: true)
                    .gridColumnAlignment(alignment(column).horizontal)
            }
        }
    }

    private func alignment(_ column: Int) -> Alignment {
        guard table.align.indices.contains(column) else { return .leading }
        return switch table.align[column] {
        case .left: .leading
        case .center: .center
        case .right: .trailing
        }
    }
}

/// Images appear as their description: iOS grants the app the chosen file only,
/// not the pictures beside it, and remote ones must not load on their own.
private func attributed(_ content: [Inline]) -> AttributedString {
    content.reduce(into: AttributedString()) { result, inline in
        switch inline {
        case .text(let run):
            var piece = AttributedString(run.text)
            var intent: InlinePresentationIntent = []
            if run.style.strong { intent.insert(.stronglyEmphasized) }
            if run.style.emphasis { intent.insert(.emphasized) }
            if run.style.code { intent.insert(.code) }
            if run.style.strikethrough { intent.insert(.strikethrough) }
            piece.inlinePresentationIntent = intent
            if let link = run.link { piece.link = URL(string: link) }
            result += piece
        case .image(let image):
            var piece = AttributedString("🖼 \(image.alt.isEmpty ? image.url : image.alt)")
            piece.link = URL(string: image.url)
            result += piece
        case .lineBreak:
            result += AttributedString("\n")
        }
    }
}
