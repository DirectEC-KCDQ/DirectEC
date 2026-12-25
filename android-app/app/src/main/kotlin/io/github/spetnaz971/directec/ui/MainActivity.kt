// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.pm.ActivityInfo
import android.os.Bundle
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.bigpicture.BigPictureActivity
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.phoneLocales
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Rotation
import io.github.spetnaz971.directec.data.Wallpaper
import io.github.spetnaz971.directec.session.MenuPads
import io.github.spetnaz971.directec.session.PlayGame
import io.github.spetnaz971.directec.session.SessionLaunch
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val model by lazy { AppModel.of(application) }
    private val pads by lazy { MenuPads(this, steering::lean) }
    private val steering by lazy {
        Steering(window.decorView, model::turnTab, model::callBigPicture) { if (onBackPressedDispatcher.hasEnabledCallbacks()) onBackPressedDispatcher.onBackPressed() }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) model.open(Screen.Main(Tab.Games))
        lifecycleScope.launch {
            model.preferences.options.map { it.language }.distinctUntilChanged().collect { Texts.speak(assets, it, phoneLocales()) }
        }
        turn(model.preferences.options.value.rotation)
        val opens = savedInstanceState == null && ValueAnimator.areAnimatorsEnabled() && model.preferences.options.value.playsOpening
        setContent {
            val options by model.preferences.options.collectAsStateWithLifecycle()
            var isOpening by remember { mutableStateOf(opens) }
            LaunchedEffect(options.playsOpening) {
                splashScreen.setSplashScreenTheme(if (options.playsOpening) R.style.DirectEC else R.style.DirectEC_Plain)
            }
            LaunchedEffect(options.rotation) { turn(options.rotation) }
            LaunchedEffect(Unit) { model.keepCurrent() }
            DirectEcTheme(options.theme) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    App(model, isCovered = isOpening)
                    if (isOpening) Opening({ isOpening = false })
                }
            }
        }
    }

    private fun turn(rotation: Rotation) {
        requestedOrientation = when (rotation) {
            Rotation.System -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            Rotation.Vertical -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            Rotation.Console -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        }
    }

    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        model.sounds.hear(event)
        val isPressed = event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0 && KeyEvent.isGamepadButton(event.keyCode)
        if (isPressed && isOfPad(event) && model.preferences.options.value.playsPadSounds) {
            window.decorView.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        }
        return super.dispatchKeyEvent(event)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean = steering.press(event) || super.onKeyDown(keyCode, event)

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        steering.lean(event)
        return super.onGenericMotionEvent(event)
    }

    override fun onStart() {
        super.onStart()
        pads.start()
    }

    override fun onStop() {
        pads.stop()
        super.onStop()
    }

    override fun onPause() {
        steering.stop()
        super.onPause()
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        model.sounds.touched()
        return super.dispatchTouchEvent(event)
    }
}

private val Tab.icon: Int get() = when (this) {
    Tab.Games -> R.drawable.ic_games
    Tab.Stores -> R.drawable.ic_platforms
    Tab.Components -> R.drawable.ic_components
    Tab.Doctor -> R.drawable.ic_doctor
    Tab.Options -> R.drawable.ic_options
}

@Composable
fun App(model: AppModel, isCovered: Boolean = false) = Heard(model.sounds) {
    val screens by model.screens.collectAsStateWithLifecycle()
    val notice by model.notice.collectAsStateWithLifecycle()
    val session = rememberLauncherForActivityResult(PlayGame()) { model.ended(it) }
    val play = { game: Game -> model.play(game, session::launch).let {} }
    val context = LocalContext.current
    LaunchedEffect(Unit) { for (call in model.bigPictureCalls) model.openBigPicture(session::launch) { BigPictureActivity.open(context) } }
    val anchors = remember { TipAnchors() }
    val screen = screens.last()

    BackHandler(screens.size > 1 || screen != Screen.Main(Tab.Games)) {
        if (screen == Screen.AddGame) model.cancelImport()
        model.back()
    }
    val view = LocalView.current
    LaunchedEffect(Unit) {
        model.sounds.prepare()
        view.isSoundEffectsEnabled = false
    }
    LaunchedEffect(notice) { if (notice != null) model.sounds.play(Sound.Alert) }
    val states = rememberSaveableStateHolder()
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val motion = remember { WallpaperMotion() }
    val light = LocalLight.current
    val isPlain = options.wallpaper == Wallpaper.Plain
    if (isPlain) {
        Ambient(model, screen)
    } else {
        WallpaperView(options.wallpaper, isMenuInFront(screen) || notice != null, options.movesWallpaper, motion)
    }
    val keys = rememberSaveable(saver = Keys.saver) { Keys() }
    val margin = with(LocalDensity.current) { remember(this) { Margin(56.dp.toPx()) } }
    LaunchedEffect(screens) { keys.keep((screens + Tab.entries.map { Screen.Main(it) }).map { it.toString() }) }
    val panes = if (isPlain) light else light.copy(cover = if (light.isDay) 0.82f else 0.80f)
    CompositionLocalProvider(LocalTipAnchors provides anchors, LocalLight provides panes, LocalBringIntoViewSpec provides margin) {
        BoxWithConstraints(Modifier.fillMaxSize().followed(motion).safeDrawingPadding()) {
            val isWide = maxWidth > maxHeight && maxWidth >= 600.dp
            val content = @Composable {
                states.SaveableStateProvider(screen.toString()) {
                    Keyed(screen.toString(), isCovered, keys) { Content(model, screen, isWide, play, session::launch) }
                }
            }
            if (screen is Screen.Main) {
                val direction = if (isWide) FocusDirection.Left else FocusDirection.Down
                val chosen = remember { FocusRequester() }
                val watched = Modifier.onFocusChanged { keys.isOnTabs = it.hasFocus }.enteredBy(direction, chosen) { keys.isOnPage }
                LaunchedEffect(screen.tab) { if (keys.isOnTabs) chosen.requestFocus() }
                Tabs(screen.tab, isWide, model::choose, watched, chosen, content)
            } else {
                content()
            }
        }
        val isDiscordOpen by model.isDiscordOpen.collectAsStateWithLifecycle()
        if (notice == null && !isCovered) if (isDiscordOpen) DiscordHost(model, anchors) else TipHost(model, anchors)
    }
    if (!isCovered) notice?.let { NoticeDialog(it, model) }
}

@Composable
private fun Content(
    model: AppModel,
    screen: Screen,
    isWide: Boolean,
    play: (Game) -> Unit,
    start: (SessionLaunch) -> Unit,
) {
    when (screen) {
        is Screen.Main -> when (screen.tab) {
            Tab.Games -> GamesScreen(model)
            Tab.Stores -> StoresScreen(model, start)
            Tab.Components -> ComponentsScreen(model)
            Tab.Doctor -> DoctorScreen(model)
            Tab.Options -> OptionsScreen(model)
        }
        is Screen.GamePage -> GameScreen(model, screen.id, isWide, play)
        is Screen.Engine -> EngineScreen(model, screen.id)
        is Screen.Translation -> TranslationScreen(model, screen.id, isWide)
        is Screen.Modules -> ModulesScreen(model, screen.id)
        is Screen.Saves -> SavesScreen(model, screen.id)
        is Screen.Shaders -> ShadersScreen(model, screen.id)
        is Screen.Achievements -> AchievementsScreen(model, screen.id)
        Screen.AddGame -> AddGameScreen(model)
        Screen.Log -> LogScreen(model)
        Screen.About -> AboutScreen(model)
        Screen.ComponentLicences -> ComponentLicencesScreen(model)
        Screen.Licences -> LicencesScreen(model)
        Screen.Device -> DeviceScreen(model)
        Screen.Storage -> StorageScreen(model)
        Screen.Feedback -> FeedbackScreen(model)
        Screen.Personalize -> PersonalizeScreen(model)
        Screen.Updates -> UpdatesScreen(model)
        Screen.SteamSignIn -> SteamSignInScreen(model, isWide)
        Screen.EpicSignIn -> EpicSignInScreen(model)
        Screen.Downloads -> DownloadsScreen(model, start)
        is Screen.Legal -> LegalScreen(model, screen.text)
    }
}

@Composable
private fun TabIcon(tab: Tab) = when (tab) {
    Tab.Doctor -> Box(Modifier.size(24.dp), Alignment.Center) { Image(painterResource(tab.icon), null, Modifier.requiredSize(28.dp)) }
    else -> Icon(painterResource(tab.icon), null)
}

@Composable
private fun TabLabel(tab: Tab, isCurrent: Boolean) = Text(
    tab.label, maxLines = 1, softWrap = false, fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
    autoSize = TextAutoSize.StepBased(9.sp, 12.sp, 0.5.sp),
)

@Composable
private fun Modifier.barrier(): Modifier {
    if (LocalLight.current.cover == 1f) return this
    val color = MaterialTheme.colorScheme.background.copy(alpha = 0.86f)
    return drawBehind { drawRect(color, size = size.copy(height = size.height * 2)) }
}

@Composable
private fun Tabs(
    current: Tab,
    isWide: Boolean,
    onSelect: (Tab) -> Unit,
    modifier: Modifier,
    chosen: FocusRequester,
    content: @Composable () -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    val framed = @Composable { tab: Tab, source: MutableInteractionSource ->
        (if (tab == current) Modifier.focusRequester(chosen) else Modifier).answering().focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
    }
    if (isWide) {
        Row(Modifier.fillMaxSize()) {
            NavigationRail(
                modifier.fillMaxHeight().padding(start = 8.dp).tip(Tip.Navigate),
                containerColor = Color.Transparent,
            ) {
                Column(Modifier.fillMaxHeight(), Arrangement.Center) {
                    for (tab in Tab.entries) {
                        val source = remember { MutableInteractionSource() }
                        NavigationRailItem(
                            modifier = framed(tab, source),
                            interactionSource = source,
                            selected = tab == current,
                            onClick = { onSelect(tab) },
                            icon = { TabIcon(tab) },
                            label = { TabLabel(tab, tab == current) },
                            colors = NavigationRailItemDefaults.colors(
                                selectedIconColor = colors.onSecondaryContainer, selectedTextColor = colors.onSecondaryContainer,
                                indicatorColor = colors.secondaryContainer,
                            ),
                        )
                        Spacer(Modifier.height(4.dp))
                    }
                }
            }
            content()
        }
    } else {
        Column(Modifier.fillMaxSize()) {
            Column(Modifier.weight(1f)) { content() }
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.surfaceContainerHigh))
            NavigationBar(modifier.tip(Tip.Navigate).barrier(), containerColor = Color.Transparent) {
                for (tab in Tab.entries) {
                    val source = remember { MutableInteractionSource() }
                    NavigationBarItem(
                        modifier = framed(tab, source),
                        interactionSource = source,
                        selected = tab == current,
                        onClick = { onSelect(tab) },
                        icon = { TabIcon(tab) },
                        label = { TabLabel(tab, tab == current) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = colors.onSecondaryContainer, selectedTextColor = colors.onSecondaryContainer,
                            indicatorColor = colors.secondaryContainer,
                        ),
                    )
                }
            }
        }
    }
}

@Composable
internal fun NoticeDialog(notice: Notice, model: AppModel) {
    val action = AppModel.actionOf(notice.remedy)
    var isLast by remember(notice) { mutableStateOf(false) }
    val heed = { if (isLast) model.preferences.change { it.copy(warnsOfProblems = false) } }
    val close = {
        heed()
        model.dismissNotice()
    }
    Window(
        onDismissRequest = close,
        title = { Text(notice.title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(notice.text)
                if (notice.isAlert) {
                    CheckRow(tr("Ne plus afficher"), isLast, { isLast = it })
                    if (isLast) Help(tr("À réactiver dans Paramètres › Aide."))
                }
            }
        },
        confirmButton = {
            if (action == null) {
                ActionButton(tr("Compris"), close, isMain = true)
            } else {
                ActionButton(action, {
                    heed()
                    model.apply(notice)
                }, isMain = true)
            }
        },
        dismissButton = {
            if (action != null) ActionButton(tr("Plus tard"), close)
        },
    )
}
