package io.github.ao_jeferson.mdsuite

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

/** Colors of a document. The same values are in crates/mdsuite-desktop/src/theme.rs. */
class DocumentColors(
    val isDark: Boolean,
    private val headings: List<Int>,
    inlineCode: Int,
    highlight: Int,
    link: Int,
    private val alerts: Map<String, Int>,
    private val tokens: Map<String, Int>,
) {
    val inlineCode = rgb(inlineCode)
    val highlight = rgb(highlight)
    val link = rgb(link)

    fun heading(level: Int) = rgb(headings[level.coerceIn(1, 3) - 1])

    fun alert(name: String) = alerts[name]?.let(::rgb)

    fun token(kind: String?) = tokens[kind]?.let(::rgb) ?: Color.Unspecified

    fun author(color: Pair<Int, Int>) = rgb(if (isDark) color.second else color.first)
}

private fun rgb(value: Int) = Color(value or (0xff shl 24))

private val Light = DocumentColors(
    isDark = false,
    headings = listOf(0x0550ae, 0x0f766e, 0x8250df),
    inlineCode = 0xb3256b,
    highlight = 0xfff1a3,
    link = 0x0969da,
    alerts = mapOf(
        "note" to 0x0969da,
        "tip" to 0x1a7f37,
        "important" to 0x8250df,
        "warning" to 0x9a6700,
        "caution" to 0xd1242f,
    ),
    tokens = mapOf(
        "keyword" to 0xcf222e,
        "string" to 0x0a5080,
        "comment" to 0x59636e,
        "number" to 0x0550ae,
        "type" to 0x953800,
        "function" to 0x8250df,
        "property" to 0x116329,
        "added" to 0x1a7f37,
        "removed" to 0xd1242f,
    ),
)

private val Dark = DocumentColors(
    isDark = true,
    headings = listOf(0x79c0ff, 0x5eead4, 0xd2a8ff),
    inlineCode = 0xf2a2c8,
    highlight = 0x5c4a00,
    link = 0x4493f8,
    alerts = mapOf(
        "note" to 0x4493f8,
        "tip" to 0x3fb950,
        "important" to 0xab7df8,
        "warning" to 0xd29922,
        "caution" to 0xf85149,
    ),
    tokens = mapOf(
        "keyword" to 0xff7b72,
        "string" to 0xa5d6ff,
        "comment" to 0x9198a1,
        "number" to 0x79c0ff,
        "type" to 0xffa657,
        "function" to 0xd2a8ff,
        "property" to 0x7ee787,
        "added" to 0x3fb950,
        "removed" to 0xf85149,
    ),
)

val LocalDocumentColors = staticCompositionLocalOf { Light }

@Composable
fun ReaderTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val context = LocalContext.current
    val colors = when {
        Build.VERSION.SDK_INT >= 31 && dark -> dynamicDarkColorScheme(context)
        Build.VERSION.SDK_INT >= 31 -> dynamicLightColorScheme(context)
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colorScheme = colors) {
        CompositionLocalProvider(LocalDocumentColors provides if (dark) Dark else Light, content)
    }
}
