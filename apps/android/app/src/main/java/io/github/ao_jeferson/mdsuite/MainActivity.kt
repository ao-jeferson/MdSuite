package io.github.ao_jeferson.mdsuite

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row as LayoutRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val RELOAD_CHECK = 1_000L

class MainActivity : ComponentActivity() {
    private val model: ReaderModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) open(intent)
        setContent { ReaderTheme { ReaderScreen(model) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        open(intent)
    }

    private fun open(intent: Intent) {
        // Only content that another app shares, never a path into this one.
        val uri = intent.data?.takeIf { it.scheme == "content" } ?: return
        if (intent.action == Intent.ACTION_VIEW) model.open(uri)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ReaderScreen(model: ReaderModel) {
    val scope = rememberCoroutineScope()
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val snackbar = remember { SnackbarHostState() }
    var showOutline by remember { mutableStateOf(false) }
    val openFile = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) {
        it?.let { uri: Uri -> model.open(uri) }
    }
    val openTree = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) {
        it?.let { tree: Uri ->
            model.openFolder(tree)
            scope.launch { drawer.open() }
        }
    }
    // Many apps do not know the type of a Markdown file.
    val pickFile = { openFile.launch(arrayOf("text/*", "application/octet-stream")) }
    val pickFolder = { openTree.launch(null) }

    val message = model.message
    LaunchedEffect(message) {
        if (message != null) {
            snackbar.showSnackbar(message)
            model.message = null
        }
    }
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(owner) {
        owner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                model.reloadIfChanged()
                delay(RELOAD_CHECK)
            }
        }
    }
    BackHandler(drawer.isOpen) { scope.launch { drawer.close() } }

    val hasLibrary = model.library != null || model.isScanning
    ModalNavigationDrawer(
        drawerState = drawer,
        gesturesEnabled = hasLibrary,
        drawerContent = {
            ModalDrawerSheet {
                FileList(model) { file ->
                    scope.launch { drawer.close() }
                    model.open(file.uri, file.path)
                }
            }
        },
    ) {
        Scaffold(
            snackbarHost = { SnackbarHost(snackbar) },
            topBar = {
                TopAppBar(
                    title = {
                        Text(
                            model.document?.name ?: stringResource(R.string.app_name),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    },
                    navigationIcon = {
                        if (hasLibrary) {
                            Tool(R.drawable.ic_menu, R.string.files) {
                                scope.launch { drawer.open() }
                            }
                        }
                    },
                    actions = {
                        if (model.document?.outline?.isNotEmpty() == true) {
                            Tool(R.drawable.ic_outline, R.string.outline) { showOutline = true }
                        }
                        Tool(R.drawable.ic_file, R.string.open, pickFile)
                        Tool(R.drawable.ic_folder, R.string.open_folder, pickFolder)
                    },
                )
            },
        ) { padding ->
            val document = model.document
            if (document == null) {
                Welcome(padding, pickFile, pickFolder)
            } else {
                DocumentView(model, document, padding)
            }
        }
    }

    val document = model.document
    if (showOutline && document != null) {
        ModalBottomSheet(onDismissRequest = { showOutline = false }) {
            LazyColumn {
                items(document.outline) { (row, heading) ->
                    Text(
                        heading.content.plainText(),
                        Modifier
                            .fillMaxWidth()
                            .clickable {
                                showOutline = false
                                model.goTo(row)
                            }
                            .padding(
                                start = 24.dp + 14.dp * (heading.level - 1),
                                end = 24.dp,
                                top = 12.dp,
                                bottom = 12.dp,
                            ),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@Composable
private fun Tool(icon: Int, text: Int, action: () -> Unit) {
    IconButton(action) { Icon(painterResource(icon), stringResource(text)) }
}

@Composable
private fun Welcome(padding: PaddingValues, pickFile: () -> Unit, pickFolder: () -> Unit) {
    Column(
        Modifier.fillMaxSize().padding(padding).padding(32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            stringResource(R.string.welcome),
            style = MaterialTheme.typography.headlineSmall,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            stringResource(R.string.welcome_hint),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(24.dp))
        LayoutRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Button(pickFile) { Text(stringResource(R.string.open)) }
            OutlinedButton(pickFolder) { Text(stringResource(R.string.open_folder)) }
        }
    }
}

@Composable
private fun DocumentView(model: ReaderModel, document: OpenDocument, padding: PaddingValues) {
    val list = rememberLazyListState()
    val target = model.target
    LaunchedEffect(target) { target?.let { list.scrollToItem(it.first) } }
    Box(Modifier.fillMaxSize().padding(padding), contentAlignment = Alignment.TopCenter) {
        SelectionContainer(Modifier.widthIn(max = 780.dp)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                state = list,
                contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 48.dp),
            ) {
                itemsIndexed(document.rows, contentType = { _, row -> row.block::class }) { _, row ->
                    RowView(row, model::picture, model::follow)
                }
            }
        }
    }
}

@Composable
private fun FileList(model: ReaderModel, open: (LibraryFile) -> Unit) {
    var filter by remember { mutableStateOf("") }
    val library = model.library
    val shown = remember(library, filter) {
        library?.documents.orEmpty().filter { it.name.contains(filter.trim(), ignoreCase = true) }
    }
    OutlinedTextField(
        filter,
        { filter = it },
        Modifier.fillMaxWidth().padding(16.dp),
        label = { Text(stringResource(R.string.filter)) },
        singleLine = true,
    )
    val status = when {
        library == null -> R.string.scanning
        library.documents.isEmpty() -> R.string.no_files
        library.truncated -> R.string.truncated
        else -> null
    }
    if (status != null) {
        Text(
            stringResource(status),
            Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    LazyColumn {
        items(shown) { file ->
            val isOpen = model.document?.path == file.path
            Column(
                Modifier
                    .fillMaxWidth()
                    .clickable { open(file) }
                    .padding(horizontal = 20.dp, vertical = 10.dp),
            ) {
                Text(
                    file.name,
                    fontWeight = if (isOpen) FontWeight.Bold else null,
                    maxLines = 1,
                    overflow = TextOverflow.MiddleEllipsis,
                )
                if (file.folder.isNotEmpty()) {
                    Text(
                        file.folder,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 1,
                        overflow = TextOverflow.StartEllipsis,
                    )
                }
            }
        }
    }
}
