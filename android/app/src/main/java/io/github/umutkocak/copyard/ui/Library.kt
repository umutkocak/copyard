package io.github.umutkocak.copyard.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Folder
import io.github.umutkocak.copyard.core.Found
import io.github.umutkocak.copyard.core.Kinds
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.Stack
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** Cards that are read at once. More follow while one scrolls. */
private const val PART = 60

/** What the library shows. It outlives a turn of the phone. */
class LibraryState {
    var words by mutableStateOf("")
    var scope by mutableStateOf<Scope>(Scope.All)
    var found by mutableStateOf<Found?>(null)
    var overview by mutableStateOf(Overview())
    var limit by mutableStateOf(PART)
    /** In the order in which they were chosen. */
    var chosen by mutableStateOf(emptySet<Long>())
    var kind by mutableStateOf<Kinds?>(null)
    var open by mutableStateOf<Long?>(null)
    var isSearching by mutableStateOf(false)
    val messages = SnackbarHostState()

    suspend fun read() {
        overview = Clips.overview()
        val folder = (scope as? Scope.InFolder)?.id
        if (folder != null && overview.folder(folder) == null) scope = Scope.All
        found = Clips.find(words, scope, limit, kind?.number)
    }

    fun show(new: Scope) {
        scope = new
        limit = PART
    }
}

@Composable
fun Library(state: LibraryState, onDevices: () -> Unit, onSettings: () -> Unit, onKeyboard: () -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val grid = rememberLazyGridState()
    var newFolder by remember { mutableStateOf<Set<Long>?>(null) }
    var adding by remember { mutableStateOf(false) }

    LaunchedEffect(state.words, state.scope, state.limit, state.kind) {
        // Whoever types fast is not asked after every letter.
        if (state.words.isNotEmpty()) delay(70)
        state.read()
    }
    LaunchedEffect(Unit) { Clips.changes.collectLatest { state.read() } }
    val isNearEnd by remember { derivedStateOf { (grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0) > state.limit - 16 } }
    LaunchedEffect(isNearEnd) { if (isNearEnd && (state.found?.total ?: 0) > state.limit) state.limit += PART }
    LaunchedEffect(state.scope, state.words.isEmpty()) { grid.scrollToItem(0) }
    BackHandler(state.chosen.isNotEmpty()) { state.chosen = emptySet() }
    BackHandler(state.chosen.isEmpty() && (state.words.isNotEmpty() || state.kind != null || state.scope != Scope.All)) {
        if (state.words.isNotEmpty() || state.kind != null) {
            state.words = ""
            state.kind = null
        } else {
            state.show(Scope.All)
        }
    }

    val copied = stringResource(R.string.copied)
    val undo = stringResource(R.string.undo)
    val resources = androidx.compose.ui.platform.LocalResources.current
    fun say(text: String) = scope.launch {
        state.messages.currentSnackbarData?.dismiss()
        state.messages.showSnackbar(text, duration = SnackbarDuration.Short)
    }
    fun copy(clip: Clip, isPlain: Boolean = false) = scope.launch {
        if (Board.put(context, clip, isPlain)) {
            haptics.performHapticFeedback(HapticFeedbackType.Confirm)
            say(copied)
        }
    }
    fun delete(clips: Set<Long>) = scope.launch {
        Clips.delete(clips)
        state.chosen = emptySet()
        state.messages.currentSnackbarData?.dismiss()
        val text = resources.getQuantityString(R.plurals.deleted, clips.size, clips.size)
        if (state.messages.showSnackbar(text, undo, duration = SnackbarDuration.Long) == SnackbarResult.ActionPerformed) Clips.restore(clips)
    }

    Box(Modifier.fillMaxSize().background(palette.ground)) {
        Column(Modifier.fillMaxSize()) {
            Spacer(Modifier.windowInsetsPadding(WindowInsets.statusBars))
            if (state.chosen.isEmpty()) {
                TopBar(onDevices, onSettings) { adding = true }
            } else {
                ChoiceBar(
                    state,
                    onCopy = {
                        scope.launch {
                            val order = state.found?.clips.orEmpty().filter { it.id in state.chosen && it.face !is Face.Image }
                            val texts = order.mapNotNull { Clips.detail(it.id)?.text }
                            if (texts.isNotEmpty()) {
                                Board.putText(context, texts.joinToString(if (texts.any { '\n' in it }) "\n\n" else "\n"))
                                say(copied)
                            }
                            state.chosen = emptySet()
                        }
                    },
                    onStack = {
                        val clips = state.found?.clips.orEmpty().associateBy { it.id }
                        Stack.startWithClips(state.chosen.mapNotNull(clips::get))
                        state.chosen = emptySet()
                    },
                    onNewFolder = { newFolder = state.chosen },
                    onDelete = { delete(state.chosen) },
                )
            }
            Chips(state)
            val found = state.found
            when {
                found == null -> Spacer(Modifier.weight(1f))
                found.clips.isEmpty() -> Nothing(state, found, Modifier.weight(1f), onDevices, onKeyboard)
                else -> LazyVerticalGrid(
                    GridCells.Adaptive(if (Prefs.showsRows) 340.dp else 158.dp),
                    Modifier.weight(1f),
                    grid,
                    PaddingValues(
                        start = 16.dp,
                        end = 16.dp,
                        top = 6.dp,
                        bottom = WindowInsets.navigationBars.union(WindowInsets.ime).asPaddingValues().calculateBottomPadding() + 92.dp,
                    ),
                    horizontalArrangement = Arrangement.spacedBy(if (Prefs.showsRows) 8.dp else 12.dp),
                    verticalArrangement = Arrangement.spacedBy(if (Prefs.showsRows) 8.dp else 12.dp),
                ) {
                    items(found.clips, { it.id }, contentType = { if (Prefs.showsRows) null else it.face::class }) { clip ->
                        var isMenuOpen by remember { mutableStateOf(false) }
                        Box(Modifier.animateItem()) {
                            val folder = state.overview.folder(clip.group)
                            val place = (state.chosen.indexOf(clip.id) + 1).takeIf { it > 0 }
                            val copyLabel = stringResource(R.string.copy)
                            val onCopy = if (state.chosen.isEmpty() && !Prefs.tapCopies) ({ copy(clip); Unit }) else null
                            val onHold = {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                if (state.chosen.isEmpty()) isMenuOpen = true else state.toggle(clip.id)
                            }
                            val onTap = {
                                when {
                                    state.chosen.isNotEmpty() -> state.toggle(clip.id)
                                    Prefs.tapCopies -> copy(clip)
                                    else -> state.open = clip.id
                                }
                            }
                            if (Prefs.showsRows) {
                                ClipRow(clip, folder, Modifier.fillMaxWidth(), place, copyLabel, onCopy, onHold) { onTap() }
                            } else {
                                ClipCard(clip, folder, Modifier.fillMaxWidth().height(158.dp), place = place, copyLabel = copyLabel, onCopy = onCopy, onLongClick = onHold) { onTap() }
                            }
                            CardMenu(
                                clip,
                                state.overview.folders,
                                isMenuOpen,
                                onClose = { isMenuOpen = false },
                                onOpen = { state.open = clip.id },
                                onCopy = { copy(clip, it) },
                                onSelect = { state.toggle(clip.id) },
                                onNewFolder = { newFolder = setOf(clip.id) },
                                onDelete = { delete(setOf(clip.id)) },
                            )
                        }
                    }
                }
            }
        }
        Column(
            Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(Brush.verticalGradient(listOf(palette.ground.copy(alpha = 0f), palette.ground)))
                .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime))
                .padding(start = 16.dp, end = 16.dp, top = 22.dp, bottom = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Messages(state.messages)
            StackPill()
            SearchField(state)
        }
    }

    state.open?.let { id ->
        DetailSheet(id, state.overview, onClose = { state.open = null }, onCopy = { clip, isPlain -> copy(clip, isPlain) }, onCopyText = { text ->
            Board.putText(context, text)
            haptics.performHapticFeedback(HapticFeedbackType.Confirm)
            say(copied)
        }, onNewFolder = { newFolder = setOf(id) }, onDelete = {
            state.open = null
            delete(setOf(id))
        })
    }
    newFolder?.let { clips ->
        NameDialog(stringResource(R.string.new_folder), stringResource(R.string.folder_name), stringResource(R.string.create), "", { newFolder = null }) { name ->
            newFolder = null
            state.chosen = emptySet()
            scope.launch { Clips.addFolder(name)?.let { if (clips.isNotEmpty()) Clips.file(clips, it) } }
        }
    }
    if (adding) {
        AddSheet(
            onClose = { adding = false },
            onPaste = {
                adding = false
                scope.launch { if (Board.take(context, isAsked = true) != Board.Taken.Saved) say(resources.getString(R.string.nothing_to_paste)) }
            },
            onNote = { text ->
                adding = false
                scope.launch { Clips.add(text, null, null, isOnPurpose = true) }
            },
            onFolder = {
                adding = false
                newFolder = emptySet()
            },
        )
    }
}

private fun LibraryState.toggle(id: Long) {
    chosen = if (id in chosen) chosen - id else chosen + id
}

@Composable
private fun TopBar(onDevices: () -> Unit, onSettings: () -> Unit, onAdd: () -> Unit) {
    val palette = LocalPalette.current
    val devices by Clips.devices.collectAsStateNow()
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        RoundButton(R.drawable.ic_settings, stringResource(R.string.settings), onClick = onSettings)
        // On a narrow phone it becomes smaller before anything is cut off.
        BasicText(
            "copyard",
            Modifier.weight(1f).padding(start = 2.dp),
            TextStyle(palette.accentInk, fontFamily = Wordmark, fontWeight = FontWeight.ExtraBold, letterSpacing = (-0.02).em),
            maxLines = 1,
            autoSize = TextAutoSize.StepBased(12.sp, 27.sp, 1.sp),
        )
        val showsRows = Prefs.showsRows
        RoundButton(if (showsRows) R.drawable.ic_grid else R.drawable.ic_rows, stringResource(if (showsRows) R.string.show_cards else R.string.show_rows)) { Prefs.changeShowsRows(!showsRows) }
        Box {
            val state = when {
                devices.connected > 0 -> pluralStringResource(R.plurals.connected_devices, devices.connected, devices.connected)
                devices.isOn -> stringResource(R.string.not_connected)
                else -> stringResource(R.string.connect_device)
            }
            RoundButton(R.drawable.ic_devices, state, tint = if (devices.connected > 0) palette.accentInk else palette.ink, onClick = onDevices)
            if (devices.isOn) {
                Box(
                    Modifier
                        .align(Alignment.TopEnd)
                        .padding(2.dp)
                        .background(palette.ground, CircleShape)
                        .padding(2.dp)
                        .background(if (devices.connected > 0) palette.good else palette.ink3, CircleShape)
                        .padding(4.dp),
                )
            }
        }
        RoundButton(R.drawable.ic_add, stringResource(R.string.add), onClick = onAdd)
    }
}

@Composable
private fun ChoiceBar(state: LibraryState, onCopy: () -> Unit, onStack: () -> Unit, onNewFolder: () -> Unit, onDelete: () -> Unit) {
    val palette = LocalPalette.current
    val scope = rememberCoroutineScope()
    var isFiling by remember { mutableStateOf(false) }
    val chosen = state.chosen
    val arePinned = state.found?.clips.orEmpty().filter { it.id in chosen }.all { it.isPinned }
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(2.dp), Alignment.CenterVertically) {
        RoundButton(R.drawable.ic_dismiss, stringResource(R.string.cancel)) { state.chosen = emptySet() }
        Words(pluralStringResource(R.plurals.chosen, chosen.size, chosen.size), Modifier.weight(1f).padding(start = 10.dp), Type.head, lines = 1)
        QuietButton(R.drawable.ic_copy, stringResource(R.string.copy), onClick = onCopy)
        QuietButton(R.drawable.ic_stack, stringResource(R.string.stack), onClick = onStack)
        QuietButton(if (arePinned) R.drawable.ic_pin_filled else R.drawable.ic_pin, stringResource(if (arePinned) R.string.unpin else R.string.pin)) {
            scope.launch { Clips.pin(chosen, !arePinned) }
            state.chosen = emptySet()
        }
        Box {
            QuietButton(R.drawable.ic_folder, stringResource(R.string.folder)) { isFiling = true }
            DropdownMenu(isFiling, { isFiling = false }) {
                FolderItems(state.overview.folders, null, onNewFolder = {
                    isFiling = false
                    onNewFolder()
                }) { folder ->
                    isFiling = false
                    scope.launch { Clips.file(chosen, folder) }
                    state.chosen = emptySet()
                }
            }
        }
        QuietButton(R.drawable.ic_delete, stringResource(R.string.delete), tint = palette.danger, onClick = onDelete)
    }
}

@Composable
private fun Chips(state: LibraryState) {
    val palette = LocalPalette.current
    val overview = state.overview
    val showsKinds = state.isSearching || state.words.isNotEmpty() || state.kind != null
    val row = rememberLazyListState()
    // A row keeps what it shows when something comes in front of it, and then nobody would see the kinds.
    LaunchedEffect(showsKinds) { row.scrollToItem(0) }
    LazyRow(
        Modifier.fillMaxWidth(),
        row,
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // Whoever searches may know what it was. Otherwise these would only be in the way.
        if (showsKinds) {
            items(Kinds.entries.size, { "k$it" }) { at ->
                val kind = Kinds.entries[at]
                Chip(stringResource(kind.label), state.kind == kind, icon = kind.icon) { state.kind = kind.takeIf { it != state.kind } }
            }
        }
        item("all") { Chip(stringResource(R.string.all), state.scope == Scope.All, icon = R.drawable.ic_clipboard) { state.show(Scope.All) } }
        if (overview.pinned > 0 || state.scope == Scope.Pinned) {
            item("pinned") { Chip(stringResource(R.string.pinned), state.scope == Scope.Pinned, icon = R.drawable.ic_pin, color = palette.pin) { state.show(Scope.Pinned) } }
        }
        items(overview.folders.size, { "f${overview.folders[it].id}" }) { at ->
            val folder = overview.folders[at]
            var isOpen by remember { mutableStateOf(false) }
            Chip(folder.name, state.scope == Scope.InFolder(folder.id), icon = R.drawable.ic_folder, color = palette.folder(folder.color)) {
                if (state.scope == Scope.InFolder(folder.id)) isOpen = true else state.show(Scope.InFolder(folder.id))
            }
            if (isOpen) FolderDialog(folder) { isOpen = false }
        }
        items(overview.topics.size, { "t${overview.topics[it].id}" }) { at ->
            val topic = overview.topics[at]
            Chip(topic.name, state.scope == Scope.About(topic.id), icon = iconOfTopic(topic.id)) { state.show(Scope.About(topic.id)) }
        }
    }
}

/** The groups that make themselves, by their number in `topics.rs`. */
internal fun iconOfTopic(topic: Int): Int = when (topic) {
    1 -> R.drawable.ic_sparkle
    2 -> R.drawable.ic_code
    3 -> R.drawable.ic_chat
    4 -> R.drawable.ic_movies
    5 -> R.drawable.ic_cart
    6 -> R.drawable.ic_money
    7 -> R.drawable.ic_airplane
    8 -> R.drawable.ic_food
    9 -> R.drawable.ic_briefcase
    10 -> R.drawable.ic_book
    11 -> R.drawable.ic_palette
    12 -> R.drawable.ic_heart_pulse
    13 -> R.drawable.ic_games
    14 -> R.drawable.ic_contact_card
    else -> R.drawable.ic_tag
}

@Composable
fun SearchField(state: LibraryState) {
    val palette = LocalPalette.current
    val focus = LocalFocusManager.current
    val label = stringResource(R.string.search)
    Row(
        Modifier
            .widthIn(max = 560.dp)
            .fillMaxWidth()
            .height(54.dp)
            .shadow(if (palette.isDark) 0.dp else 10.dp, CircleShape, ambientColor = palette.accent.copy(alpha = 0.25f), spotColor = palette.accent.copy(alpha = 0.25f))
            .background(palette.raised, CircleShape)
            .border(0.5.dp, palette.line, CircleShape)
            .padding(start = 18.dp, end = 6.dp),
        Arrangement.spacedBy(11.dp),
        Alignment.CenterVertically,
    ) {
        Symbol(R.drawable.ic_search, tint = palette.ink2, size = 21.dp)
        BasicTextField(
            state.words,
            { state.words = it },
            Modifier.weight(1f).onFocusChanged { state.isSearching = it.isFocused }.semantics { contentDescription = label },
            textStyle = Type.body.copy(color = palette.ink, fontSize = 16.sp),
            singleLine = true,
            cursorBrush = SolidColor(palette.accentInk),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
            decorationBox = { field ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (state.words.isEmpty()) Words(stringResource(R.string.search_hint), style = Type.body.copy(fontSize = 16.sp), color = palette.ink3, lines = 1)
                    field()
                }
            },
        )
        if (state.words.isNotEmpty()) QuietButton(R.drawable.ic_dismiss, stringResource(R.string.clear)) { state.words = "" }
    }
}

@Composable
private fun Messages(messages: SnackbarHostState) {
    val palette = LocalPalette.current
    SnackbarHost(messages) { data ->
        AnimatedVisibility(true, enter = fadeIn() + slideInVertically { it }, exit = fadeOut() + slideOutVertically { it }) {
            Row(
                Modifier
                    .padding(bottom = 10.dp)
                    .shadow(8.dp, CircleShape)
                    .background(if (palette.isDark) Color(0xFFF1F4F6) else Color(0xFF1D2127), CircleShape)
                    .padding(horizontal = 18.dp, vertical = 11.dp),
                Arrangement.spacedBy(16.dp),
                Alignment.CenterVertically,
            ) {
                val ink = if (palette.isDark) Color(0xFF15191B) else Color.White
                Words(data.visuals.message, style = Type.label, color = ink, lines = 2)
                data.visuals.actionLabel?.let {
                    Words(it, Modifier.pressable { data.performAction() }, Type.label.copy(fontWeight = FontWeight.SemiBold), if (palette.isDark) Color(0xFF2B5FD4) else Color(0xFF9CC0FF), lines = 1)
                }
            }
        }
    }
}

/** What comes next from the stack. The keyboard pastes it. */
@Composable
private fun StackPill() {
    val palette = LocalPalette.current
    val stack by Stack.state.collectAsStateNow()
    val now = stack ?: return
    Row(
        Modifier
            .padding(bottom = 10.dp)
            .widthIn(max = 560.dp)
            .fillMaxWidth()
            .background(palette.accent, androidx.compose.foundation.shape.RoundedCornerShape(20.dp))
            .padding(start = 16.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Symbol(R.drawable.ic_stack, tint = Color.White)
        Column(Modifier.weight(1f)) {
            Words(now.current?.label.orEmpty().ifEmpty { stringResource(R.string.picture) }, style = Type.label, color = Color.White, lines = 1)
            Words(stringResource(R.string.stack_help, now.at + 1, now.entries.size), style = Type.small, color = Color.White.copy(alpha = 0.85f), lines = 2)
        }
        QuietButton(R.drawable.ic_dismiss, stringResource(R.string.stack_stop), tint = Color.White, onClick = Stack::stop)
    }
}

@Composable
private fun CardMenu(
    clip: Clip,
    folders: List<Folder>,
    isOpen: Boolean,
    onClose: () -> Unit,
    onOpen: () -> Unit,
    onCopy: (Boolean) -> Unit,
    onSelect: () -> Unit,
    onNewFolder: () -> Unit,
    onDelete: () -> Unit,
) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var isFiling by remember(isOpen) { mutableStateOf(false) }
    @Composable
    fun Item(text: Int, icon: Int, color: Color = palette.ink, staysOpen: Boolean = false, onClick: () -> Unit) = DropdownMenuItem(
        { Words(stringResource(text), style = Type.body, color = color) },
        {
            if (!staysOpen) onClose()
            onClick()
        },
        leadingIcon = { Symbol(icon, tint = if (color == palette.ink) palette.ink2 else color) },
    )
    DropdownMenu(isOpen, onClose, containerColor = palette.raised, shape = androidx.compose.foundation.shape.RoundedCornerShape(18.dp)) {
        if (isFiling) {
            FolderItems(folders, clip.group, onNewFolder = {
                onClose()
                onNewFolder()
            }) { folder ->
                onClose()
                scope.launch { Clips.file(listOf(clip.id), folder) }
            }
            return@DropdownMenu
        }
        Item(R.string.copy, R.drawable.ic_copy) { onCopy(false) }
        if (clip.face !is Face.Image && clip.face !is Face.Color) Item(R.string.copy_plain, R.drawable.ic_text) { onCopy(true) }
        Item(R.string.share, R.drawable.ic_share) { scope.launch { share(context, clip) } }
        HorizontalDivider(color = palette.line)
        Item(R.string.open, R.drawable.ic_open, onClick = onOpen)
        Item(if (clip.isPinned) R.string.unpin else R.string.pin, if (clip.isPinned) R.drawable.ic_pin_filled else R.drawable.ic_pin) {
            scope.launch { Clips.pin(listOf(clip.id), !clip.isPinned) }
        }
        Item(R.string.folder, R.drawable.ic_folder, staysOpen = true) { isFiling = true }
        Item(R.string.select, R.drawable.ic_select, onClick = onSelect)
        HorizontalDivider(color = palette.line)
        Item(R.string.delete, R.drawable.ic_delete, palette.danger, onClick = onDelete)
    }
}

@Composable
internal fun FolderItems(folders: List<Folder>, current: Long?, onNewFolder: () -> Unit, onPick: (Long?) -> Unit) {
    val palette = LocalPalette.current
    folders.forEach { folder ->
        DropdownMenuItem(
            { Words(folder.name, Modifier.padding(start = (folder.depth * 14).dp), lines = 1) },
            { onPick(if (folder.id == current) null else folder.id) },
            leadingIcon = { Symbol(R.drawable.ic_folder, tint = palette.folder(folder.color)) },
            trailingIcon = if (folder.id == current) ({ Symbol(R.drawable.ic_check, tint = palette.accentInk) }) else null,
        )
    }
    DropdownMenuItem(
        { Words(stringResource(R.string.new_folder)) },
        onNewFolder,
        leadingIcon = { Symbol(R.drawable.ic_folder_add) },
    )
}

/** Nothing was found, or nothing is there yet. Then it says how clips get here. */
@Composable
private fun Nothing(state: LibraryState, found: Found, modifier: Modifier, onDevices: () -> Unit, onKeyboard: () -> Unit) {
    val palette = LocalPalette.current
    val isNew = state.words.isEmpty() && state.scope == Scope.All
    Column(
        modifier.fillMaxWidth().padding(horizontal = 26.dp).padding(bottom = 90.dp),
        Arrangement.Center,
        Alignment.CenterHorizontally,
    ) {
        if (!isNew) {
            Symbol(R.drawable.ic_search, tint = palette.ink3, size = 30.dp)
            Words(stringResource(if (state.words.isEmpty()) R.string.empty_here else R.string.nothing_found), Modifier.padding(top = 12.dp), Type.head)
            found.close?.let { close ->
                Words(stringResource(R.string.did_you_mean, close), Modifier.padding(top = 10.dp).pressable { state.words = close }, color = palette.accentInk)
            }
            return@Column
        }
        Words(stringResource(R.string.welcome), style = Type.title)
        Words(stringResource(R.string.welcome_text), Modifier.padding(top = 6.dp, bottom = 20.dp).widthIn(max = 400.dp), color = palette.ink2)
        Sheet {
            Line(stringResource(R.string.way_devices), help = stringResource(R.string.way_devices_help), icon = R.drawable.ic_devices, tint = palette.accentInk, onClick = onDevices)
            Line(stringResource(R.string.way_keyboard), help = stringResource(R.string.way_keyboard_help), icon = R.drawable.ic_keyboard, tint = palette.folder(7), onClick = onKeyboard)
            ShotsLine(R.drawable.ic_screenshot, palette.folder(3))
            Line(stringResource(R.string.way_share), help = stringResource(R.string.way_share_help), icon = R.drawable.ic_share, tint = palette.folder(4))
        }
    }
}
