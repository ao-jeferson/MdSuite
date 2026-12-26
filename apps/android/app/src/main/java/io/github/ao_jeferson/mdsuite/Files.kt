package io.github.ao_jeferson.mdsuite

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.OpenableColumns
import java.io.ByteArrayOutputStream

const val MAX_FILE_BYTES = 64L * 1024 * 1024
private const val MAX_FILES = 5_000
private const val MAX_FOLDERS = 5_000
private val MARKDOWN = setOf("md", "markdown", "mdown", "mkd", "mkdn")
private val PICTURES = setOf("png", "jpg", "jpeg", "gif", "webp", "bmp")
private val SKIPPED_FOLDERS = setOf("node_modules", "target", "__pycache__")

/** A file in the open folder. The path starts at that folder. */
data class LibraryFile(val path: String, val uri: Uri) {
    val name get() = path.substringAfterLast('/')
    val folder get() = path.substringBeforeLast('/', "")
}

class Library(
    val documents: List<LibraryFile>,
    val truncated: Boolean,
    private val byPath: Map<String, Uri>,
) {
    /** The README nearest the top, or else the first file. */
    val first
        get() = documents
            .filter { it.name.lowercase().startsWith("readme.") }
            .minByOrNull { it.path.count { c -> c == '/' } }
            ?: documents.firstOrNull()

    /** The file that a link in the document at [from] points to. */
    fun resolve(from: String, link: String): LibraryFile? {
        val parts = from.split('/').dropLast(1).toMutableList()
        for (part in link.split('/')) {
            when (part) {
                "", "." -> {}
                ".." -> if (parts.removeLastOrNull() == null) return null
                else -> parts += part
            }
        }
        val path = parts.joinToString("/")
        return byPath[path]?.let { LibraryFile(path, it) }
    }
}

fun isMarkdown(name: String) = name.substringAfterLast('.', "").lowercase() in MARKDOWN

/** Find the documents of a folder that the person chose, and their pictures. */
fun ContentResolver.scan(tree: Uri): Library {
    val documents = mutableListOf<LibraryFile>()
    val byPath = mutableMapOf<String, Uri>()
    val folders = ArrayDeque(listOf(DocumentsContract.getTreeDocumentId(tree) to ""))
    var visited = 0
    var truncated = false
    while (folders.isNotEmpty()) {
        if (documents.size >= MAX_FILES || ++visited > MAX_FOLDERS) {
            truncated = true
            break
        }
        val (folder, path) = folders.removeFirst()
        for ((id, name, type) in children(tree, folder)) {
            val child = if (path.isEmpty()) name else "$path/$name"
            val uri = DocumentsContract.buildDocumentUriUsingTree(tree, id)
            when {
                name.startsWith('.') -> {}
                type == Document.MIME_TYPE_DIR ->
                    if (name !in SKIPPED_FOLDERS) folders += id to child
                isMarkdown(name) -> {
                    byPath[child] = uri
                    documents += LibraryFile(child, uri)
                }
                name.substringAfterLast('.', "").lowercase() in PICTURES -> byPath[child] = uri
            }
        }
    }
    documents.sortWith(compareBy({ it.folder.lowercase() }, { it.name.lowercase() }))
    return Library(documents, truncated, byPath)
}

private fun ContentResolver.children(
    tree: Uri,
    folder: String,
): List<Triple<String, String, String>> {
    val uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, folder)
    val columns =
        arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE)
    // A folder that cannot be read is left out.
    val cursor = runCatching { query(uri, columns, null, null, null) }.getOrNull()
    return cursor?.use {
        buildList {
            while (it.moveToNext()) {
                add(Triple(it.getString(0), it.getString(1).orEmpty(), it.getString(2).orEmpty()))
            }
        }
    }.orEmpty()
}

fun ContentResolver.displayName(uri: Uri): String {
    val columns = arrayOf(OpenableColumns.DISPLAY_NAME)
    val cursor = runCatching { query(uri, columns, null, null, null) }.getOrNull()
    val name = cursor?.use { if (it.moveToFirst()) it.getString(0) else null }
    return name ?: uri.lastPathSegment.orEmpty().substringAfterLast('/')
}

/** Null when the app that owns the file does not say. */
fun ContentResolver.modifiedTime(uri: Uri): Long? = runCatching {
    query(uri, arrayOf(Document.COLUMN_LAST_MODIFIED), null, null, null)?.use {
        if (it.moveToFirst() && !it.isNull(0)) it.getLong(0) else null
    }
}.getOrNull()

/** Null when the file is over the limit. */
fun ContentResolver.readLimited(uri: Uri): ByteArray? {
    val out = ByteArrayOutputStream()
    checkNotNull(openInputStream(uri)).use {
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val count = it.read(buffer)
            if (count < 0) break
            if (out.size() + count > MAX_FILE_BYTES) return null
            out.write(buffer, 0, count)
        }
    }
    return out.toByteArray()
}
