package io.github.ao_jeferson.mdsuite

import org.json.JSONArray
import org.json.JSONObject

/** The Rust engine. */
object Engine {
    init {
        System.loadLibrary("mdsuite_android")
    }

    /** The document as JSON in UTF-8, or null on failure. */
    private external fun parse(input: ByteArray): ByteArray?

    fun document(input: ByteArray): List<Block> {
        val json = checkNotNull(parse(input)) { "The engine failed" }
        return blocks(JSONObject(String(json, Charsets.UTF_8)).getJSONArray("blocks"))
    }
}

// The document tree. It mirrors crates/mdsuite-engine/src/document.rs.

sealed interface Block {
    data class Heading(val level: Int, val id: String, val content: List<Inline>) : Block
    data class Paragraph(val content: List<Inline>) : Block
    data class Code(val tokens: List<Token>) : Block
    data class Quote(val alert: String?, val blocks: List<Block>) : Block
    data class ItemList(val start: Long?, val items: List<Item>) : Block
    data class Table(val align: List<String>, val rows: List<List<List<Inline>>>) : Block
    data class Footnote(val label: String, val blocks: List<Block>) : Block
    data object Rule : Block
}

data class Item(val checked: Boolean?, val blocks: List<Block>)

data class Token(val kind: String?, val text: String)

sealed interface Inline {
    data class Text(val text: String, val style: Style, val link: String?) : Inline
    data class Image(val url: String, val alt: String) : Inline
    data object LineBreak : Inline
}

data class Style(
    val strong: Boolean,
    val emphasis: Boolean,
    val strikethrough: Boolean,
    val code: Boolean,
    val highlight: Boolean,
    /** For the light and the dark theme. */
    val color: Pair<Int, Int>?,
)

fun List<Inline>.plainText() = joinToString("") {
    when (it) {
        is Inline.Text -> it.text
        is Inline.Image -> it.alt
        Inline.LineBreak -> " "
    }
}

private fun <T> JSONArray.map(read: (Int) -> T) = List(length(), read)

private fun JSONObject.text(name: String) = if (isNull(name)) null else getString(name)

private fun blocks(json: JSONArray): List<Block> = json.map { block(json.getJSONObject(it)) }

private fun inlines(json: JSONArray): List<Inline> = json.map { inline(json.getJSONObject(it)) }

private fun tokens(json: JSONArray) = json.map {
    val token = json.getJSONObject(it)
    Token(token.text("kind"), token.getString("text"))
}

private fun block(json: JSONObject): Block {
    val type = json.getString("type")
    if (type == "rule") return Block.Rule
    if (type == "paragraph") return Block.Paragraph(inlines(json.getJSONArray("value")))
    if (type == "html") return Block.Code(tokens(json.getJSONArray("value")))
    val value = json.getJSONObject("value")
    return when (type) {
        "heading" -> Block.Heading(
            value.getInt("level"),
            value.getString("id"),
            inlines(value.getJSONArray("content")),
        )
        "code" -> Block.Code(tokens(value.getJSONArray("tokens")))
        "quote" -> Block.Quote(value.text("alert"), blocks(value.getJSONArray("blocks")))
        "footnote" -> Block.Footnote(value.getString("label"), blocks(value.getJSONArray("blocks")))
        "list" -> {
            val items = value.getJSONArray("items")
            Block.ItemList(
                if (value.isNull("start")) null else value.getLong("start"),
                items.map {
                    val item = items.getJSONObject(it)
                    val checked = if (item.isNull("checked")) null else item.getBoolean("checked")
                    Item(checked, blocks(item.getJSONArray("blocks")))
                },
            )
        }
        "table" -> {
            fun row(cells: JSONArray) = cells.map { inlines(cells.getJSONArray(it)) }
            val align = value.getJSONArray("align")
            val rows = value.getJSONArray("rows")
            Block.Table(
                align.map(align::getString),
                listOf(row(value.getJSONArray("header"))) + rows.map { row(rows.getJSONArray(it)) },
            )
        }
        else -> error("Unknown block: $type")
    }
}

private fun inline(json: JSONObject): Inline {
    val type = json.getString("type")
    if (type == "lineBreak") return Inline.LineBreak
    val value = json.getJSONObject("value")
    if (type == "image") return Inline.Image(value.getString("url"), value.getString("alt"))
    val style = value.getJSONObject("style")
    val color = style.optJSONObject("color")
    return Inline.Text(
        value.getString("text"),
        Style(
            strong = style.getBoolean("strong"),
            emphasis = style.getBoolean("emphasis"),
            strikethrough = style.getBoolean("strikethrough"),
            code = style.getBoolean("code"),
            highlight = style.getBoolean("highlight"),
            color = color?.let { it.getInt("light") to it.getInt("dark") },
        ),
        value.text("link"),
    )
}
