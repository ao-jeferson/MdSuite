package io.github.ao_jeferson.mdsuite

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row as LayoutRow
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val INDENT = 26.dp
private val MAX_CELL_WIDTH = 260.dp
private const val MAX_PICTURE_SIDE = 2048

@Composable
fun RowView(row: Row, picture: (String) -> Uri?, follow: (String) -> Unit) {
    val colors = LocalDocumentColors.current
    LayoutRow(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
        for (alert in row.quotes) {
            val color = colors.alert(alert) ?: MaterialTheme.colorScheme.outline
            Box(Modifier.width(4.dp).fillMaxHeight().background(color))
            Box(Modifier.width(14.dp))
        }
        if (row.depth > 1) Box(Modifier.width(INDENT * (row.depth - 1)))
        if (row.depth > 0) {
            Text(
                row.marker.orEmpty(),
                Modifier.widthIn(min = INDENT).padding(top = 3.dp, end = 6.dp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = BODY,
            )
        }
        Box(Modifier.weight(1f)) { BlockView(row, picture, follow) }
    }
}

@Composable
private fun BlockView(row: Row, picture: (String) -> Uri?, follow: (String) -> Unit) {
    val colors = LocalDocumentColors.current
    when (val block = row.block) {
        is Block.Heading -> {
            val size = listOf(28, 23, 20, 18, 16, 15)[block.level.coerceIn(1, 6) - 1]
            Text(
                styled(block.content, colors, follow),
                Modifier
                    .padding(top = if (block.level < 3) 18.dp else 12.dp, bottom = 6.dp)
                    .semantics { heading() },
                color = colors.heading(block.level),
                fontSize = size.sp,
                lineHeight = (size * 1.25).sp,
                fontWeight = FontWeight.Bold,
            )
        }
        is Block.Paragraph -> {
            val alert = row.alert
            if (alert != null) {
                Text(
                    stringResource(alertName(alert)),
                    Modifier.padding(vertical = 4.dp),
                    color = colors.alert(alert) ?: Color.Unspecified,
                    fontWeight = FontWeight.Bold,
                )
            } else {
                Paragraph(block.content, if (row.depth > 0) 3 else 6, picture, follow)
            }
        }
        is Block.Code -> Text(
            remember(block, colors) { code(block.tokens, colors) },
            Modifier
                .padding(vertical = 6.dp)
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.surfaceContainer, RoundedCornerShape(8.dp))
                .horizontalScroll(rememberScrollState())
                .padding(12.dp),
            fontFamily = FontFamily.Monospace,
            fontSize = 13.sp,
            lineHeight = 19.sp,
            softWrap = false,
        )
        is Block.Table -> TableView(block, follow)
        Block.Rule -> HorizontalDivider(Modifier.padding(vertical = 14.dp))
        // These are already split into rows.
        is Block.Quote, is Block.ItemList, is Block.Footnote -> {}
    }
}

private fun alertName(alert: String) = when (alert) {
    "tip" -> R.string.tip
    "important" -> R.string.important
    "warning" -> R.string.warning
    "caution" -> R.string.caution
    else -> R.string.note
}

/** Pictures go on their own line, between the stretches of text. */
@Composable
private fun Paragraph(
    content: List<Inline>,
    space: Int,
    picture: (String) -> Uri?,
    follow: (String) -> Unit,
) {
    val parts = remember(content) {
        val parts = mutableListOf<Any>()
        var text = mutableListOf<Inline>()
        for (inline in content) {
            val uri = (inline as? Inline.Image)?.let { picture(it.url) }
            if (uri == null) {
                text += inline
                continue
            }
            if (text.isNotEmpty()) parts.add(text)
            parts.add(uri to inline.alt)
            text = mutableListOf()
        }
        if (text.isNotEmpty()) parts.add(text)
        parts.toList()
    }
    val colors = LocalDocumentColors.current
    Column(Modifier.padding(vertical = space.dp)) {
        for (part in parts) {
            if (part is Pair<*, *>) {
                Picture(part.first as Uri, part.second as String)
            } else {
                @Suppress("UNCHECKED_CAST")
                Text(styled(part as List<Inline>, colors, follow), style = BODY)
            }
        }
    }
}

private val BODY = TextStyle(fontSize = 16.sp, lineHeight = 25.sp)

@Composable
private fun Picture(uri: Uri, alt: String) {
    val files = LocalContext.current.contentResolver
    val bitmap by produceState<ImageBitmap?>(null, uri) {
        value = withContext(Dispatchers.IO) {
            runCatching {
                val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                files.openInputStream(uri).use { BitmapFactory.decodeStream(it, null, size) }
                var sample = 1
                while (maxOf(size.outWidth, size.outHeight) / sample > MAX_PICTURE_SIDE) sample *= 2
                val options = BitmapFactory.Options().apply { inSampleSize = sample }
                files.openInputStream(uri).use { BitmapFactory.decodeStream(it, null, options) }
            }.getOrNull()?.asImageBitmap()
        }
    }
    val image = bitmap
    if (image == null) {
        Text(alt, fontStyle = FontStyle.Italic)
    } else {
        Image(
            image,
            alt,
            Modifier.padding(vertical = 4.dp).widthIn(max = image.width.dp),
            contentScale = ContentScale.FillWidth,
        )
    }
}

@Composable
private fun TableView(table: Block.Table, follow: (String) -> Unit) {
    val colors = LocalDocumentColors.current
    val line = MaterialTheme.colorScheme.outlineVariant
    val header = MaterialTheme.colorScheme.surfaceContainer
    val columns = table.rows.first().size
    Layout(
        modifier = Modifier
            .padding(vertical = 8.dp)
            .horizontalScroll(rememberScrollState())
            .border(1.dp, line),
        content = {
            table.rows.forEachIndexed { y, cells ->
                cells.forEachIndexed { x, cell ->
                    Text(
                        styled(cell, colors, follow),
                        Modifier
                            .background(if (y == 0) header else Color.Transparent)
                            .border(0.5.dp, line)
                            .padding(horizontal = 12.dp, vertical = 7.dp),
                        fontSize = 15.sp,
                        lineHeight = 21.sp,
                        fontWeight = if (y == 0) FontWeight.Bold else null,
                        textAlign = when (table.align.getOrNull(x)) {
                            "center" -> TextAlign.Center
                            "right" -> TextAlign.End
                            else -> TextAlign.Start
                        },
                    )
                }
            }
        },
    ) { cells, _ ->
        val limit = MAX_CELL_WIDTH.roundToPx()
        val widths = IntArray(columns)
        cells.forEachIndexed { index, cell ->
            val width = cell.maxIntrinsicWidth(Constraints.Infinity).coerceAtMost(limit)
            widths[index % columns] = maxOf(widths[index % columns], width)
        }
        val rows = cells.chunked(columns).map { row ->
            val height = row.withIndex().maxOf { (x, cell) -> cell.maxIntrinsicHeight(widths[x]) }
            height to row.mapIndexed { x, cell -> cell.measure(Constraints.fixed(widths[x], height)) }
        }
        layout(widths.sum(), rows.sumOf { it.first }) {
            var top = 0
            for ((height, row) in rows) {
                var left = 0
                for (cell in row) {
                    cell.place(left, top)
                    left += cell.width
                }
                top += height
            }
        }
    }
}

private fun code(tokens: List<Token>, colors: DocumentColors) = buildAnnotatedString {
    tokens.forEachIndexed { index, token ->
        val text = if (index == tokens.lastIndex) token.text.trimEnd('\n') else token.text
        withStyle(SpanStyle(color = colors.token(token.kind))) { append(text) }
    }
}

@Composable
private fun styled(
    content: List<Inline>,
    colors: DocumentColors,
    follow: (String) -> Unit,
): AnnotatedString {
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    val codeBackground = MaterialTheme.colorScheme.surfaceContainer
    return remember(content, colors, muted, codeBackground) {
        buildAnnotatedString {
            for (inline in content) {
                when (inline) {
                    Inline.LineBreak -> append('\n')
                    is Inline.Image -> {
                        val style = SpanStyle(color = muted, fontStyle = FontStyle.Italic)
                        withStyle(style) { append(inline.alt.ifEmpty { inline.url }) }
                    }
                    is Inline.Text -> {
                        val style = inline.style.span(colors, codeBackground)
                        val link = inline.link
                        if (link == null) {
                            withStyle(style) { append(inline.text) }
                        } else {
                            val look = SpanStyle(colors.link, textDecoration = TextDecoration.Underline)
                            val action = LinkAnnotation.Clickable(link, TextLinkStyles(look)) {
                                follow(link)
                            }
                            withLink(action) { withStyle(style) { append(inline.text) } }
                        }
                    }
                }
            }
        }
    }
}

private fun Style.span(colors: DocumentColors, codeBackground: Color) = SpanStyle(
    color = color?.let(colors::author) ?: if (code) colors.inlineCode else Color.Unspecified,
    fontWeight = if (strong) FontWeight.Bold else null,
    fontStyle = if (emphasis) FontStyle.Italic else null,
    fontFamily = if (code) FontFamily.Monospace else null,
    fontSize = if (code) 0.9.em else TextUnit.Unspecified,
    textDecoration = if (strikethrough) TextDecoration.LineThrough else null,
    background = when {
        highlight -> colors.highlight
        code -> codeBackground
        else -> Color.Unspecified
    },
)
