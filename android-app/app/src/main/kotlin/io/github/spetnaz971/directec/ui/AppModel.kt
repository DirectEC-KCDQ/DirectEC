// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec.ui

import android.app.Application
import android.content.Context
import android.graphics.Bitmap
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.spetnaz971.directec.bigpicture.BigPicture
import io.github.spetnaz971.directec.bigpicture.canShowPages
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.AppliedTreatment
import io.github.spetnaz971.directec.core.Backend
import io.github.spetnaz971.directec.core.Cause
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicInstall
import io.github.spetnaz971.directec.core.EpicProduct
import io.github.spetnaz971.directec.core.EpicStart
import io.github.spetnaz971.directec.core.Executable
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.GameProgram
import io.github.spetnaz971.directec.core.Hardware
import io.github.spetnaz971.directec.core.Installed
import io.github.spetnaz971.directec.core.NativeBackend
import io.github.spetnaz971.directec.core.Probe
import io.github.spetnaz971.directec.core.Remedy
import io.github.spetnaz971.directec.core.Resolved
import io.github.spetnaz971.directec.core.SaveCopy
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.ShaderExport
import io.github.spetnaz971.directec.core.ShaderStatus
import io.github.spetnaz971.directec.core.SignInGuard
import io.github.spetnaz971.directec.core.SteamApp
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.SteamStatus
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.TranslationTuning
import io.github.spetnaz971.directec.core.Treatment
import io.github.spetnaz971.directec.core.Usage
import io.github.spetnaz971.directec.core.WindowsModule
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.messageOf
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.core.trCore
import io.github.spetnaz971.directec.data.Capture
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.CatalogEntry
import io.github.spetnaz971.directec.data.Covers
import io.github.spetnaz971.directec.data.Doctor
import io.github.spetnaz971.directec.data.FEED
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.InstallPlace
import io.github.spetnaz971.directec.data.Library
import io.github.spetnaz971.directec.data.News
import io.github.spetnaz971.directec.data.Order
import io.github.spetnaz971.directec.data.Preferences
import io.github.spetnaz971.directec.data.READING
import io.github.spetnaz971.directec.data.STEAM_PREFIX
import io.github.spetnaz971.directec.data.Setup
import io.github.spetnaz971.directec.data.ShaderLibrary
import io.github.spetnaz971.directec.data.Shelf
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.data.SteamStore
import io.github.spetnaz971.directec.data.Storage
import io.github.spetnaz971.directec.data.StoreGame
import io.github.spetnaz971.directec.data.Stores
import io.github.spetnaz971.directec.data.Update
import io.github.spetnaz971.directec.data.Updates
import io.github.spetnaz971.directec.data.Volume
import io.github.spetnaz971.directec.data.changedBy
import io.github.spetnaz971.directec.data.clearCaches
import io.github.spetnaz971.directec.data.copyTree
import io.github.spetnaz971.directec.data.decodePicture
import io.github.spetnaz971.directec.data.deliver
import io.github.spetnaz971.directec.data.describePhone
import io.github.spetnaz971.directec.data.download
import io.github.spetnaz971.directec.data.epicKey
import io.github.spetnaz971.directec.data.epicPicture
import io.github.spetnaz971.directec.data.epicRootOn
import io.github.spetnaz971.directec.data.epicRoots
import io.github.spetnaz971.directec.data.gameId
import io.github.spetnaz971.directec.data.importCapture
import io.github.spetnaz971.directec.data.isPlainName
import io.github.spetnaz971.directec.data.measureStorage
import io.github.spetnaz971.directec.data.pathOfTree
import io.github.spetnaz971.directec.data.placesOf
import io.github.spetnaz971.directec.data.readPicture
import io.github.spetnaz971.directec.data.readableName
import io.github.spetnaz971.directec.data.roomOf
import io.github.spetnaz971.directec.data.steamKey
import io.github.spetnaz971.directec.data.valueOf
import io.github.spetnaz971.directec.data.volumesOf
import io.github.spetnaz971.directec.session.SessionLaunch
import io.github.spetnaz971.directec.session.SessionOutcome
import io.github.spetnaz971.directec.session.SessionService
import java.io.File
import java.io.IOException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

enum class Tab(private val french: String) {
    Games("Jeux"),
    Stores("Plateformes"),
    Components("Composants"),
    Doctor("Direct'Doctor"),
    Options("Paramètres"),
    ;

    val label: String get() = tr(french)
}

private const val STEAM_SETUP = "https://cdn.akamai.steamstatic.com/client/installer/SteamSetup.exe"
private const val STEAM_CLIENT = "steam-client"

private const val PICTURES_AT_ONCE = 4

private const val RESOLUTIONS = 8

sealed interface Screen {
    data class Main(val tab: Tab) : Screen

    data class GamePage(val id: String) : Screen

    data class Engine(val id: String) : Screen

    data class Translation(val id: String) : Screen

    data class Modules(val id: String) : Screen

    data class Saves(val id: String) : Screen

    data class Shaders(val id: String) : Screen

    data class Achievements(val id: String) : Screen

    data object AddGame : Screen

    data object Log : Screen

    data object About : Screen

    data object ComponentLicences : Screen

    data object Licences : Screen

    data object Device : Screen

    data object Storage : Screen

    data object Feedback : Screen

    data object Personalize : Screen

    data object Updates : Screen

    data object SteamSignIn : Screen

    data object EpicSignIn : Screen

    data object Downloads : Screen

    data class Legal(val text: LegalText) : Screen
}

sealed interface Import {
    data object Picking : Import

    data class Located(val tree: Uri, val name: String, val path: String?) : Import

    data class Copying(val copied: Long, val total: Long) : Import

    data object Searching : Import

    data class Choosing(val folder: File, val isCopied: Boolean, val executables: List<Executable>) : Import
}

data class Notice(
    val title: String,
    val text: String,
    val remedy: Remedy? = null,
    val gameId: String? = null,
    val isAlert: Boolean = false,
)

class AppModel @JvmOverloads constructor(
    application: Application,
    backend: Backend = NativeBackend,
    private val store: SteamStore = SteamStore(),
    shaderSource: String = ShaderLibrary.SOURCE,
    feedSource: String = FEED,
    private val stores: Stores = Stores.of(application),
    private val pictureOfEpic: suspend (String) -> ByteArray = { epicPicture(it) },
    private val showsPages: (Context) -> Boolean = ::canShowPages,
    decode: (ByteArray) -> Bitmap = ::decodePicture,
) : AndroidViewModel(application) {
    private val context get() = getApplication<Application>()
    private val core = Core(application, backend)
    val steamAccount get() = stores.steam
    val epicAccount get() = stores.epic
    val downloads get() = stores.downloads
    val preferences = Preferences(application)
    val library = Library(File(application.filesDir, "library.json"))
    val setup = Setup(application, core, Catalog.load(application))
    val covers = Covers(File(application.filesDir, "covers"), decode)
    private val shelf = Shelf(application, core, library, covers, store, pictureOfEpic) { preferences.options.value.looksForCovers == true }
    val news = News(File(application.filesDir, "news.json"), feedSource)
    val updates = Updates(application, news)
    val sounds = Sounds(application) { preferences.options.value }
    val doctor = Doctor(core, setup, library, ::sessionOf) { hardware.first { it != null }!!.gpu }
    val shaderLibrary = ShaderLibrary(core, File(application.filesDir, "shaders.json"), File(application.cacheDir, "shaders"), shaderSource)

    private val openedBigPicture = lazy { BigPicture(application, this) }
    val bigPicture by openedBigPicture

    private val mutableScreens = MutableStateFlow(listOf<Screen>(Screen.Main(Tab.Games)))
    private val mutableHardware = MutableStateFlow<Hardware?>(null)
    private val mutableNotice = MutableStateFlow<Notice?>(null)
    private val mutableDiscord = MutableStateFlow(false)
    private val mutableImport = MutableStateFlow<Import>(Import.Picking)
    private val mutableSteam = MutableStateFlow<SteamStatus?>(null)
    private val mutableSteamDownload = MutableStateFlow<Long?>(null)
    private val mutableEpicInstalls = MutableStateFlow<List<EpicInstall>>(emptyList())
    private var importJob: Job? = null
    private var signInJob: Job? = null

    val screens: StateFlow<List<Screen>> = mutableScreens.asStateFlow()
    val hardware: StateFlow<Hardware?> = mutableHardware.asStateFlow()
    val notice: StateFlow<Notice?> = mutableNotice.asStateFlow()
    val import: StateFlow<Import> = mutableImport.asStateFlow()

    val bigPictureCalls = Channel<Unit>(Channel.CONFLATED)

    private var isBigPictureWanted = false

    val steam: StateFlow<SteamStatus?> = mutableSteam.asStateFlow()

    val steamDownload: StateFlow<Long?> = mutableSteamDownload.asStateFlow()

    val epicInstalls: StateFlow<List<EpicInstall>> = mutableEpicInstalls.asStateFlow()

    val dropFolder: File? = application.getExternalFilesDir("Jeux")

    init {
        setup.offer(news.catalog)
        attempt {
            mutableHardware.value = describePhone(context, core)
            withContext(Dispatchers.IO) { File(context.cacheDir, "epic").deleteRecursively() }
            setup.installRuntimeLibraries()
            leaveReplaced()
            refreshSteam().join()
            refreshEpic().join()
            shelf.readAgain()
            shelf.dressAll()
        }
        attempt {
            steamAccount.open()
            epicAccount.open()
            downloads.resume()
        }
        viewModelScope.launch {
            downloads.done.collect { order ->
                sounds.play(Sound.Done)
                if (order is Order.EpicFiles) refreshEpic() else refreshSteam()
            }
        }
    }

    fun open(screen: Screen) = move { if (screen is Screen.Main) listOf(screen) else it + screen }

    fun back() = move { if (it.size > 1) it.dropLast(1) else listOf(Screen.Main(Tab.Games)) }

    fun turnTab(step: Int) {
        val tab = (screens.value.last() as? Screen.Main)?.tab ?: return
        open(Screen.Main(Tab.entries[(tab.ordinal + step).mod(Tab.entries.size)]))
        sounds.answer(if (step > 0) Sound.TabRight else Sound.TabLeft)
    }

    fun choose(tab: Tab) {
        val before = (screens.value.last() as? Screen.Main)?.tab
        open(Screen.Main(tab))
        sounds.answer(if (before == null || tab == before) Sound.Touch else if (tab > before) Sound.TabRight else Sound.TabLeft)
    }

    val isDiscordOpen: StateFlow<Boolean> = mutableDiscord.asStateFlow()

    fun showDiscord() {
        mutableDiscord.value = true
        sounds.answer(Sound.Open)
    }

    fun closeDiscord() {
        mutableDiscord.value = false
        sounds.answer(Sound.Close)
    }

    private fun move(change: (List<Screen>) -> List<Screen>) {
        mutableScreens.update(change)
        if (Screen.SteamSignIn !in screens.value) {
            signInJob?.cancel()
            isBigPictureWanted = false
        }
    }

    fun dismissNotice() {
        mutableNotice.value = null
    }

    private fun attempt(title: String = tr("Un problème est survenu"), work: suspend () -> Unit): Job =
        viewModelScope.launch {
            try {
                work()
            } catch (error: CoreException) {
                if (error.failure.code != "cancelled") mutableNotice.value = Notice(title, messageOf(error))
            } catch (error: IOException) {
                mutableNotice.value = Notice(title, messageOf(error))
            }
        }

    fun install(entries: List<CatalogEntry>) {
        viewModelScope.launch {
            for (entry in entries) if (!setup.install(entry)) return@launch
            leaveReplaced()
            sounds.play(Sound.Done)
        }
    }

    private suspend fun leaveReplaced() {
        if (SessionService.isRunning(context)) return
        setup.rename()
        for (new in setup.arrived()) library.replace(new)
        setup.removeReplaced()
    }

    fun importComponent(uri: Uri) = attempt { setup.import(uri, nameOf(uri) ?: "composant") }

    fun remove(component: Component) = attempt { setup.remove(component) }

    fun refreshCatalog() = attempt {
        news.refresh(isAsked = false)
        setup.offer(news.catalog)
    }

    private suspend fun nameOf(uri: Uri): String? = withContext(Dispatchers.IO) {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
    }

    fun startImport() {
        cancelImport()
        open(Screen.AddGame)
    }

    fun cancelImport() {
        importJob?.cancel()
        mutableImport.value = Import.Picking
    }

    fun locate(tree: Uri) {
        importJob = attempt {
            val document = android.provider.DocumentsContract.buildDocumentUriUsingTree(
                tree, android.provider.DocumentsContract.getTreeDocumentId(tree),
            )
            val name = nameOf(document)?.takeIf(::isPlainName) ?: tr("Jeu")
            mutableImport.value = Import.Located(tree, name, pathOfTree(tree))
        }
    }

    val canReadStorage: Boolean get() = Environment.isExternalStorageManager()

    fun useInPlace(folder: File) {
        importJob = attempt { search(folder, isCopied = false) }
    }

    fun copy(located: Import.Located) {
        importJob = attempt(tr("Copie interrompue")) {
            val root = dropFolder ?: throw IOException("no storage")
            var target = File(root, located.name)
            var number = 2
            while (target.exists()) target = File(root, "${located.name} (${number++})")
            mutableImport.value = Import.Copying(0, 0)
            copyTree(context.contentResolver, located.tree, target) { copied, total ->
                mutableImport.value = Import.Copying(copied, total)
            }
            sounds.play(Sound.Done)
            search(target, isCopied = true)
        }
        importJob?.invokeOnCompletion { if (mutableImport.value is Import.Copying) mutableImport.value = Import.Picking }
    }

    suspend fun droppedFolders(): List<File> = withContext(Dispatchers.IO) {
        val known = library.games.value.map(Game::folder)
        dropFolder?.listFiles()?.filter { it.isDirectory && it.path !in known }?.sortedBy { it.name }.orEmpty()
    }

    private suspend fun search(folder: File, isCopied: Boolean) {
        mutableImport.value = Import.Searching
        try {
            val executables = core.executables(folder.path)
            if (executables.isEmpty()) {
                mutableNotice.value = Notice(tr("Aucun jeu trouvé"), tr("Ce dossier ne contient aucun fichier .exe ou .msi."))
                mutableImport.value = Import.Picking
            } else {
                mutableImport.value = Import.Choosing(folder, isCopied, executables)
            }
        } catch (error: CoreException) {
            mutableImport.value = Import.Picking
            throw error
        }
    }

    fun add(choice: Import.Choosing, executable: Executable) = attempt(tr("Jeu non ajouté")) {
        val inspection = core.inspect(File(choice.folder, executable.path).path)
        val fingerprint = inspection.game.getValue("fingerprint").jsonPrimitive.content
        val name = shelf.nameOf(choice.folder.path, executable.path) ?: readableName(executable.path)
        val game = Game(
            id = gameId(name, fingerprint),
            name = name,
            folder = choice.folder.path,
            executable = executable.path,
            fingerprint = fingerprint,
            inspection = inspection.game,
            is32Bit = inspection.is32Bit,
            api = inspection.mainApi,
            impossibleAntiCheats = inspection.impossibleAntiCheats,
            reading = READING,
            isCopied = choice.isCopied,
        )
        library.save(game)
        cancelImport()
        back()
        open(Screen.GamePage(game.id))
        shelf.dress(game)
    }

    suspend fun installedBy(game: Game): Installed? = try {
        val found = core.installed(game.prefix)
        found.copy(executables = found.executables.filter { !it.isTool }.ifEmpty { found.executables })
            .takeIf { it.executables.isNotEmpty() }
    } catch (_: CoreException) {
        null
    }

    fun useInstalled(game: Game, installed: Installed, executable: Executable) = attempt(tr("Jeu non ajouté")) {
        val names = executable.path.split('/')
        val depth = if (names.size > 3 && names[0].startsWith("Program Files")) 2 else names.size - 1
        val folder = (listOf(installed.folder) + names.take(depth)).joinToString("/")
        val path = names.drop(depth).joinToString("/")
        val inspection = core.inspect("$folder/$path")
        core.clearCache(game.prefix, game.fingerprint)
        val name = shelf.nameOf(folder, path) ?: readableName(path)
        library.update(game.id) {
            it.copy(
                name = name,
                folder = folder,
                executable = path,
                fingerprint = inspection.game.getValue("fingerprint").jsonPrimitive.content,
                inspection = inspection.game,
                is32Bit = inspection.is32Bit,
                api = inspection.mainApi,
                impossibleAntiCheats = inspection.impossibleAntiCheats,
                reading = READING,
                isCopied = false,
                installer = game.installer ?: game.folder.takeIf { game.isCopied },
                isCoverSearched = false,
            )
        }
        library.games.value.find { it.id == game.id }?.let { shelf.dress(it) }
    }

    private val presets = viewModelScope.async(start = CoroutineStart.LAZY) { core.translationPresets() }

    suspend fun translationPresets(): Map<String, TranslationTuning> = presets.await()

    private val modules = viewModelScope.async(start = CoroutineStart.LAZY) { core.modules() }

    suspend fun modules(): List<WindowsModule> = modules.await()

    private fun localFolder(module: WindowsModule): File {
        require(module.id == "local-winmm-x64" || module.id == "local-dxgi-x64")
        return File(context.filesDir, "components/.local-x64/${module.id}")
    }

    suspend fun hasLocalModule(module: WindowsModule) = withContext(Dispatchers.IO) {
        module.files.all { File(localFolder(module), it).isFile }
    }

    fun importLocalModule(module: WindowsModule, sources: List<Uri>, ready: () -> Unit) = attempt(tr("Import impossible")) {
        withContext(Dispatchers.IO) {
            val files = sources.associateBy { nameOf(it)?.lowercase() }
            if (files.keys != module.files.toSet() || sources.size != module.files.size) {
                throw IOException(module.files.joinToString())
            }
            val folder = localFolder(module)
            val parent = folder.parentFile ?: throw IOException()
            parent.mkdirs()
            val staging = File(parent, java.util.UUID.randomUUID().toString())
            if (!staging.mkdir()) throw IOException()
            try {
                for (name in module.files) {
                    val target = File(staging, name)
                    val stream = context.contentResolver.openInputStream(files.getValue(name)) ?: throw IOException()
                    stream.use { input ->
                        target.outputStream().use { output ->
                            val buffer = ByteArray(65536)
                            var size = 0
                            while (true) {
                                val count = input.read(buffer)
                                if (count < 0) break
                                size += count
                                if (size > 32 * 1024 * 1024) throw IOException(name)
                                output.write(buffer, 0, count)
                            }
                        }
                    }
                    java.io.RandomAccessFile(target, "r").use { pe ->
                        if (pe.readUnsignedShort() != 0x4d5a) throw IOException(name)
                        pe.seek(60)
                        val offset = Integer.reverseBytes(pe.readInt()).toLong()
                        if (offset !in 64L..(pe.length() - 26)) throw IOException(name)
                        pe.seek(offset)
                        if (pe.readInt() != 0x50450000 || pe.readUnsignedShort() != 0x6486) throw IOException(name)
                        pe.seek(offset + 22)
                        if ((pe.readUnsignedShort() and 0x20) == 0 || pe.readUnsignedShort() != 0x0b02) throw IOException(name)
                    }
                }
                if (!staging.renameTo(folder)) throw IOException(module.id)
            } finally {
                staging.deleteRecursively()
            }
        }
        ready()
    }

    fun useModule(game: Game, module: WindowsModule, isOn: Boolean) = attempt {
        library.update(game.id) { current ->
            val chosen = current.player["modules"] as? JsonObject ?: JsonObject(emptyMap())
            val modules = JsonObject(chosen + (module.id to JsonPrimitive(isOn)))
            current.copy(player = JsonObject(current.player + ("modules" to modules)))
        }
    }

    val resolutions = object : LinkedHashMap<Pair<JsonObject, JsonObject>, Resolved>() {
        override fun removeEldestEntry(eldest: Map.Entry<Pair<JsonObject, JsonObject>, Resolved>) = size > RESOLUTIONS
    }

    suspend fun resolve(game: Game): Resolved =
        core.resolve(game.inspection, hardware.first { it != null }!!, game.player)

    fun change(game: Game, values: Map<String, JsonElement?>) = attempt {
        library.update(game.id) { it.changedBy(values) }
    }

    fun rename(game: Game, name: String) = attempt {
        val clean = name.trim()
        if (clean.isNotEmpty()) library.update(game.id) { it.copy(name = clean) }
    }

    suspend fun usage(game: Game): Usage = core.usage(game.prefix, game.fingerprint)

    fun clearCache(game: Game) = attempt { core.clearCache(game.prefix, game.fingerprint) }

    fun remove(game: Game, keepsSaves: Boolean) = attempt(tr("Suppression incomplète")) {
        check(!game.isFromStore) { "a store removes its own games" }
        open(Screen.Main(Tab.Games))
        if (keepsSaves) core.keepSaves(game.prefix, game.folder) else core.forgetSaves(game.prefix)
        library.remove(game.id)
        game.cover?.let { covers.remove(it) }
        core.forget(game.prefix, game.fingerprint)
        for (copy in listOfNotNull(game.folder.takeIf { game.isCopied }, game.installer)) {
            withContext(Dispatchers.IO) {
                if (!File(copy).deleteRecursively()) throw IOException("cannot delete $copy")
            }
        }
    }

    fun play(game: Game, start: (SessionLaunch) -> Unit) = attempt(tr("Lancement impossible")) {
        val isThere = withContext(Dispatchers.IO) { File(game.folder).exists() }
        if (!isThere && steam.value?.apps.orEmpty().any { it.app.id == game.steamApp && it.app.isAway }) throw CoreException(Failure("disk-away"))
        if (game.isFromSteam) prepareSteam()
        game.ownEpic?.let { epicAccount.prepare(it.game) }
        launch(SessionLaunch(game.id, game.name, sessionOf(game), preferences.options.value)) {
            library.update(game.id) { it.copy(lastPlayed = System.currentTimeMillis()) }
            start(it)
        }
    }

    private suspend fun sessionOf(game: Game): SessionRequest {
        val target = buildJsonObject {
            when {
                game.isFromSteam -> {
                    put("type", "steam")
                    put("big_picture", false)
                    put("app_id", game.steamApp)
                    put("safe_mode", steamAccount.games.value.find { it.id == game.steamApp }?.safeMode)
                }

                else -> {
                    put("type", "program")
                    put("folder", game.folder)
                    put("executable", game.executable)
                }
            }
        }
        val epic = game.ownEpic?.let { EpicStart(it.game, it.arguments, Texts.language.code) }
        val program = GameProgram(game.folder, game.executable).takeIf { game.isFromSteam }
        return request(target, resolve(game).settings, game.prefix, game.fingerprint).copy(epic = epic, program = program)
    }

    private suspend fun request(target: JsonObject, settings: JsonObject, prefix: String, fingerprint: String) =
        SessionRequest(target, settings, prefix, fingerprint, hardware.first { it != null }!!.gpu, Build.FINGERPRINT)

    private suspend fun launch(launch: SessionLaunch, start: suspend (SessionLaunch) -> Unit) {
        doctorJob?.cancelAndJoin()
        doctor.leave()
        val phone = hardware.first { it != null }!!
        val missing = setup.missing(core.components(), phone.gpu).filter { it.isVital }
        if (missing.isNotEmpty()) {
            val names = missing.joinToString(", ") { it.name }
            mutableNotice.value = Notice(tr("Composants manquants"), tr("Installe ou importe d'abord : {0}.", names))
            open(Screen.Main(Tab.Components))
            return
        }
        setup.starting(core.componentsOf(launch.request))
        downloads.hold()
        start(launch)
    }

    private var doctorJob: Job? = null

    fun examine(game: Game, symptom: String?) = visit { doctor.examine(game, symptom) }

    fun treat(game: Game, cause: Cause, treatment: Treatment) = visit {
        if (doctor.treat(game, cause, treatment, modules())) sounds.play(Sound.Done)
    }

    fun undo(game: Game, treatment: AppliedTreatment) = visit { doctor.undo(game, treatment) }

    fun conclude(game: Game, treatment: AppliedTreatment, hasWorked: Boolean) = visit { doctor.conclude(game, treatment, hasWorked) }

    private fun visit(work: suspend () -> Unit) {
        if (doctorJob?.isActive != true) doctorJob = attempt(work = work)
    }

    fun refreshSteam() = attempt {
        val status = shelf.syncSteam()
        mutableSteam.value = status
        val isExpected = downloads.list.value.any { it.order == Order.SteamClient }
        if (status.isInstalled && !status.isComplete && !isExpected) downloads.start(Order.SteamClient)
    }

    fun signInToSteam(account: String? = null, password: String = "") {
        val former = signInJob
        signInJob = attempt(tr("Connexion impossible")) {
            former?.cancelAndJoin()
            val before = steamAccount.player
            if (account == null) steamAccount.signIn() else steamAccount.signIn(account, password)
            if (before != null && before != steamAccount.player) closeBigPicture()
            signInJob = null
            if (isBigPictureWanted) bigPictureCalls.trySend(Unit)
            if (screens.value.last() == Screen.SteamSignIn) back()
            refreshSteamGames()
        }
    }

    fun confirmSteam(guard: SignInGuard, code: String) = attempt(tr("Connexion impossible")) { steamAccount.confirm(guard, code) }

    fun leaveSteam() = attempt {
        closeBigPicture()
        steamAccount.leave()
    }

    private fun closeBigPicture() {
        if (openedBigPicture.isInitialized()) bigPicture.close()
        BigPicture.forget(context)
    }

    fun switchSteam(account: String) = attempt(tr("Connexion impossible")) {
        closeBigPicture()
        steamAccount.switchTo(account)
        steamAccount.refresh(Texts.language)
    }

    fun forgetSteam(account: String) = attempt { steamAccount.forget(account) }

    fun playSafely(game: Game, isSafe: Boolean) {
        change(game, mapOf("steam_safe_mode" to JsonPrimitive(isSafe)))
        if (!isSafe || steamAccount.games.value.any { it.id == game.steamApp && it.safeMode != null }) return
        viewModelScope.launch {
            try {
                steamAccount.refresh(Texts.language)
            } catch (_: CoreException) {
            }
        }
    }

    fun refreshSteamGames() = attempt(tr("Bibliothèque non actualisée")) { steamAccount.refresh(Texts.language) }

    suspend fun places(): List<InstallPlace> = placesOf(context)

    fun askPlaces(answer: (List<InstallPlace>) -> Unit) = attempt { answer(places()) }

    fun download(game: SteamGame, isRepair: Boolean = false, on: InstallPlace? = null, account: String? = steamAccount.player) {
        if (on != null) preferences.change { it.copy(lastPlace = on.volume) }
        downloads.start(Order.SteamFiles(game, isRepair, on?.volume?.let { "$it/Steam" }, account))
    }

    fun downloadAsLast(game: SteamGame) = attempt {
        val last = preferences.options.value.lastPlace
        val who = steamAccount.player
        download(game, on = places().find { it.volume == last }, account = who)
    }

    fun abandon(order: Order) = attempt(tr("Suppression incomplète")) {
        downloads.forget(order.key)
        when (order) {
            Order.SteamClient -> {}
            is Order.SteamFiles -> {
                val isInstalled = mutableSteam.value?.apps.orEmpty().any { steamKey(it.app.id) == order.key }
                if (!isInstalled) core.removeSteamGame(order.game.id, order.game.folder)
            }
            is Order.EpicFiles -> {
                val isInstalled = mutableEpicInstalls.value.any { it.game.app == order.game.app }
                if (!isInstalled) core.removeEpicGame(order.root, order.game.app, order.game.folder)
            }
        }
    }

    fun uninstall(app: SteamApp) = attempt(tr("Suppression incomplète")) {
        downloads.forget(steamKey(app.id))
        core.removeSteamGame(app.id, File(app.folder).name)
        refreshSteam()
    }

    private val pictures = Semaphore(PICTURES_AT_ONCE)

    suspend fun coverOf(game: SteamGame): File? {
        val path = game.cover ?: return null
        return coverIn("steam-covers/${game.id}") { store.picture("steam/apps/${game.id}/$path") }
    }

    suspend fun coverOf(game: EpicProduct): File? {
        val address = game.cover ?: return null
        return coverIn("epic-covers/${epicKey(game.app)}") { pictureOfEpic(address) }
    }

    private suspend fun coverIn(name: String, fetch: suspend () -> ByteArray?): File? {
        val file = File(context.cacheDir, name)
        return pictures.withPermit {
            if (file.exists()) return@withPermit file
            try {
                val bytes = fetch() ?: return@withPermit null
                withContext(Dispatchers.IO) {
                    file.parentFile?.mkdirs()
                    file.writeBytes(bytes)
                }
                file
            } catch (_: IOException) {
                null
            }
        }
    }

    fun installSteam(start: (SessionLaunch) -> Unit) = attempt(tr("Steam non installé")) {
        val installer = fetchInstaller(STEAM_SETUP, "steam/SteamSetup.exe", mutableSteamDownload)
        startClient(STEAM_CLIENT, STEAM_PREFIX, tr("Installation de Steam"), installing(installer), installer.path, arguments("/S"), start)
    }

    private suspend fun fetchInstaller(from: String, name: String, received: MutableStateFlow<Long?>): File {
        val installer = File(context.cacheDir, name)
        try {
            received.value = 0
            installer.delete()
            download(from, installer) { received.value = it }
            sounds.play(Sound.Done)
        } finally {
            received.value = null
        }
        return installer
    }

    private fun installing(installer: File) = buildJsonObject {
        put("type", "installer")
        put("path", installer.path)
    }

    private fun arguments(text: String) = mapOf("arguments" to JsonPrimitive(text))

    fun chooseSteamSpeed(speed: SteamSpeed) = preferences.change { it.copy(steamSpeed = speed) }

    private suspend fun prepareSteam() {
        steamAccount.handOver(Texts.language)
        try {
            core.setSteamSpeed(preferences.options.value.steamSpeed)
        } catch (_: CoreException) {
        }
    }

    suspend fun achievements(game: Game): List<Achievement> =
        game.steamApp?.takeIf { game.isFromSteam }?.let { core.achievements(it, Texts.language) }?.achievements.orEmpty()

    fun callBigPicture() = attempt {
        val status = shelf.syncSteam()
        mutableSteam.value = status
        if (status.isInstalled) bigPictureCalls.trySend(Unit) else open(Screen.Main(Tab.Stores))
    }.let {}

    fun openBigPicture(start: (SessionLaunch) -> Unit, show: () -> Unit) = attempt(tr("Lancement impossible")) {
        if (preferences.options.value.usesSteamClient || !showsPages(context)) return@attempt openSteam(true, start = start).let {}
        steamAccount.open()
        if (steamAccount.state.value is SignIn.In) show() else signInForBigPicture()
    }

    fun signInForBigPicture() {
        if (screens.value.last() != Screen.SteamSignIn) open(Screen.SteamSignIn)
        isBigPictureWanted = true
    }

    fun openSteam(isBigPicture: Boolean, page: String? = null, start: (SessionLaunch) -> Unit) = attempt(tr("Lancement impossible")) {
        val program = mutableSteam.value?.program ?: return@attempt
        val target = buildJsonObject {
            put("type", "steam")
            put("big_picture", isBigPicture)
            put("page", page)
        }
        prepareSteam()
        val options = preferences.options.value
        val choices = buildMap {
            if (options.steamSpeed == SteamSpeed.Extreme) put("power_mode", JsonPrimitive("performance"))
            put("width", JsonPrimitive(0))
            put("height", JsonPrimitive(if (isBigPicture) options.bigPictureLines else 0))
        }
        startClient(STEAM_CLIENT, STEAM_PREFIX, "Steam", target, program, choices, start)
    }

    fun refreshEpic() = attempt {
        mutableEpicInstalls.value = shelf.syncEpic()
    }

    fun signInToEpic(code: String) = attempt(tr("Connexion impossible")) {
        if (screens.value.last() == Screen.EpicSignIn) back()
        epicAccount.signIn(code)
        refreshEpicGames()
    }.let {}

    fun leaveEpic() = attempt { epicAccount.leave() }

    fun refreshEpicGames() = attempt(tr("Bibliothèque non actualisée")) { epicAccount.refresh(Texts.language) }

    fun weigh(game: EpicProduct) {
        val network = context.getSystemService(ConnectivityManager::class.java)
        viewModelScope.launch { epicAccount.weigh(game) { !network.isActiveNetworkMetered } }
    }

    fun download(game: EpicProduct, installed: EpicInstall? = null, isRepair: Boolean = false, on: InstallPlace? = null) = attempt {
        if (on != null) preferences.change { it.copy(lastPlace = on.volume) }
        val root = installed?.let { File(it.folder).parent } ?: on?.volume?.let(::epicRootOn) ?: epicRoots(context).first()
        downloads.start(Order.EpicFiles(game, root, isRepair))
    }

    fun uninstall(one: EpicInstall) = attempt(tr("Suppression incomplète")) {
        val folder = File(one.folder)
        downloads.forget(epicKey(one.game.app))
        val game = library.games.value.find { it.id == epicKey(one.game.app) }
        game?.let { core.keepSaves(it.prefix, it.ownFolder) }
        core.removeEpicGame(folder.parent.orEmpty(), one.game.app, folder.name)
        game?.let { core.forget(it.prefix, it.fingerprint) }
        refreshEpic()
    }

    private suspend fun startClient(
        id: String,
        prefix: String,
        name: String,
        target: JsonObject,
        program: String,
        choices: Map<String, JsonElement>,
        start: (SessionLaunch) -> Unit,
    ) {
        val settings = core.resolve(core.inspect(program).game, hardware.first { it != null }!!, JsonObject(choices)).settings
        val games = library.games.value.filter { it.isFromSteam }.associate { File(it.folder).name to it.fingerprint }
        val request = request(target, settings, prefix, id).copy(games = games)
        launch(SessionLaunch(id, name, request, preferences.options.value)) { start(it) }
    }

    fun lookForCovers(isAllowed: Boolean) = attempt {
        preferences.change { it.copy(looksForCovers = isAllowed) }
        shelf.dressAll()
    }

    fun chooseCover(game: Game, picture: Uri) = attempt(tr("Image refusée")) {
        val bytes = withContext(Dispatchers.IO) {
            val input = context.contentResolver.openInputStream(picture) ?: throw IOException("unreadable picture")
            input.use(::readPicture)
        }
        shelf.choose(game, bytes)
    }

    fun chooseCover(game: Game, from: StoreGame) = attempt(tr("Pochette introuvable")) {
        if (!shelf.choose(game, from)) mutableNotice.value = Notice(tr("Pochette introuvable"), tr("Steam n'a pas d'image pour ce jeu."))
    }

    fun findCover(game: Game) = attempt(tr("Pochette introuvable")) { shelf.dress(game, isAsked = true) }

    suspend fun searchStore(name: String): List<StoreGame>? = try {
        store.search(name)
    } catch (_: IOException) {
        null
    }

    suspend fun saves(game: Game): List<SaveCopy> = core.saves(game.prefix)

    fun keepSaves(game: Game, then: (Boolean) -> Unit) = attempt(tr("Copie impossible")) {
        then(core.keepSaves(game.prefix, game.ownFolder) != null)
    }

    fun restoreSaves(game: Game, copy: SaveCopy) = attempt(tr("Sauvegardes inchangées")) {
        core.restoreSaves(game.prefix, game.ownFolder, copy.id)
        mutableNotice.value = Notice(tr("Sauvegardes remises en place"), tr("L'état précédent a été gardé dans la liste."))
    }

    fun exportSaves(game: Game, copy: SaveCopy, target: Uri) = attempt(tr("Export impossible")) {
        withArchive { archive ->
            core.exportSaves(game.prefix, copy.id, archive.path)
            withContext(Dispatchers.IO) { context.contentResolver.deliver(target, archive::inputStream) }
        }
    }

    fun importSaves(game: Game, source: Uri) = attempt(tr("Import impossible")) {
        withArchive { archive ->
            withContext(Dispatchers.IO) {
                val input = context.contentResolver.openInputStream(source) ?: throw IOException("unreadable file")
                input.use { archive.outputStream().use { output -> it.copyTo(output) } }
            }
            core.importSaves(game.prefix, archive.path)
        }
    }

    suspend fun shaders(game: Game): ShaderStatus = core.shaders(sessionOf(game))

    fun receiveShaders(isAllowed: Boolean) = preferences.change { it.copy(receivesShaders = isAllowed) }

    fun refreshShaders(game: Game) = viewModelScope.launch {
        val network = context.getSystemService(ConnectivityManager::class.java)
        if (preferences.options.value.receivesShaders != true || network.isActiveNetworkMetered) return@launch
        try {
            shaderLibrary.fetch(sessionOf(game), isAsked = false)
        } catch (_: IOException) {
        } catch (_: CoreException) {
        }
    }

    fun downloadShaders(game: Game, then: (String) -> Unit) = attempt(tr("Shaders non reçus")) {
        val fetched = shaderLibrary.fetch(sessionOf(game), isAsked = true)
        then(
            when {
                !fetched.isKnown && fetched.others.isNotEmpty() -> {
                    val others = fetched.others.joinToString(", ") { describe(it) }
                    tr("Aucun shader compatible avec ce téléphone. Disponibles : {0}. Rien n'a été téléchargé.", others)
                }
                !fetched.isKnown -> tr("Aucun shader disponible pour ce jeu. Partage les tiens pour contribuer.")
                fetched.added == 0 -> tr("Shaders à jour pour ce téléphone.")
                !fetched.isExact -> {
                    val added = tr(fetched.added, "{0} shader|{0} shaders")
                    tr("{0} ajoutés, issus d'une puce ou d'un pilote proches. Certains peuvent être ignorés.", added)
                }
                else -> tr("{0} ajoutés. Préparation au prochain lancement.", tr(fetched.added, "{0} shader|{0} shaders"))
            },
        )
    }

    fun exportShaders(game: Game, target: Uri, then: (ShaderExport) -> Unit) = attempt(tr("Export impossible")) {
        withArchive { archive ->
            val work = File(context.cacheDir, "shader-export")
            val exported = core.exportShaders(
                sessionOf(game), game.name, "Android ${Build.VERSION.RELEASE}", work.path, archive.path,
            )
            withContext(Dispatchers.IO) { context.contentResolver.deliver(target, archive::inputStream) }
            then(exported)
        }
    }

    fun deleteShaders(game: Game) = attempt(tr("Suppression incomplète")) {
        val session = sessionOf(game)
        core.deleteShaders(session)
        shaderLibrary.forget(session)
    }

    private suspend fun withArchive(work: suspend (File) -> Unit) {
        val archive = withContext(Dispatchers.IO) { File.createTempFile("saves", ".zip", context.cacheDir) }
        try {
            work(archive)
        } finally {
            archive.delete()
        }
    }

    fun ended(outcome: SessionOutcome?) = attempt {
        downloads.release()
        setup.ended(outcome?.hasRun == true)
        val played = library.games.value.let { games -> games.find { it.id == outcome?.gameId } ?: games.firstOrNull() }
        if (outcome?.gameId != STEAM_CLIENT) played?.let { core.keepSaves(it.prefix, it.ownFolder) }
        if (played?.isFromSteam == true || outcome?.gameId == STEAM_CLIENT) refreshSteam()
        if (played?.isFromEpic == true) refreshEpic()
        if (outcome == null) {
            alert(Notice(tr("Arrêt inattendu du jeu"), tr("Consulte le journal Direct Debug pour plus de détails."), isAlert = true))
            return@attempt
        }
        val chosen = outcome.images + outcome.frameLimit?.let { mapOf("fps_cap" to JsonPrimitive(it)) }.orEmpty()
        library.update(outcome.gameId) { it.changedBy(chosen).copy(playedSeconds = it.playedSeconds + outcome.seconds) }
        val worst = outcome.findings.firstOrNull { it.severity == "fatal" }
        val failure = outcome.failure
        val isTold = worst != null && (preferences.options.value.warnsOfProblems || failure == null)
        when {
            isTold -> alert(Notice(trCore(worst.title), tr(worst.advice), remedyFor(worst, outcome.gameId), outcome.gameId, isAlert = true))
            failure != null -> mutableNotice.value = Notice(tr("Le jeu n'a pas démarré"), messageOf(failure))
        }
    }

    private fun alert(notice: Notice) {
        if (preferences.options.value.warnsOfProblems) mutableNotice.value = notice
    }

    private suspend fun remedyFor(finding: Finding, gameId: String): Remedy? {
        val game = library.games.value.find { it.id == gameId } ?: return null
        val remedy = finding.action ?: return Remedy(ASK_DOCTOR)
        val key = remedy.key?.takeIf { remedy.type == "change-setting" } ?: return remedy
        val current = try {
            resolve(game).value(key)?.contentOrNull
        } catch (_: CoreException) {
            null
        }
        return if (current == remedy.value) Remedy(ASK_DOCTOR) else remedy
    }

    fun apply(notice: Notice) {
        dismissNotice()
        val remedy = notice.remedy ?: return
        val game = library.games.value.find { it.id == notice.gameId } ?: return
        val key = remedy.key
        val value = remedy.value
        when {
            remedy.type == "change-setting" && key != null && value != null -> change(game, mapOf(key to valueOf(value)))
            remedy.type == "change-driver" -> open(Screen.Engine(game.id))
            remedy.type == "install-redistributable" -> open(Screen.Modules(game.id))
            remedy.type == ASK_DOCTOR -> open(Screen.Main(Tab.Doctor))
        }
    }

    suspend fun probe(): Probe = core.probe()

    suspend fun volumes(): List<Volume> = volumesOf(context)

    suspend fun room(): Pair<Long, Long> = roomOf(context)

    suspend fun storage(): Storage = measureStorage(context, core, library.games.value)

    fun clearCaches() = attempt(tr("Cache non vidé")) { clearCaches(context, core) }

    fun searchUpdate() = attempt { updates.search() }

    fun keepCurrent() = viewModelScope.launch {
        if (!preferences.options.value.staysCurrent) return@launch
        val network = context.getSystemService(ConnectivityManager::class.java)
        val mayDownload = !network.isActiveNetworkMetered
        updates.keepCurrent(mayDownload)
        setup.offer(news.catalog)
        val phone = hardware.first { it != null }!!
        if (!mayDownload) return@launch
        try {
            for (entry in setup.renewals(phone.gpu)) setup.install(entry)
            leaveReplaced()
        } catch (_: CoreException) {
        }
    }

    fun installUpdate(update: Update) = attempt { updates.install(update) }

    fun update(update: Update) = attempt {
        if (updates.fetch(update)) {
            sounds.play(Sound.Done)
            updates.install(update)
        }
    }

    fun importCapture(picture: Uri, then: (Capture) -> Unit) = attempt(tr("Image refusée")) { then(importCapture(context, picture)) }

    fun export(text: String, target: Uri) = attempt(tr("Export impossible")) {
        withContext(Dispatchers.IO) { context.contentResolver.deliver(target) { text.byteInputStream() } }
    }

    override fun onCleared() = sounds.release()

    suspend fun lastLog(): String = withContext(Dispatchers.IO) {
        val file = File(context.filesDir, "logs/session.log")
        if (file.exists()) file.readText() else ""
    }

    fun exportLog(target: Uri) = viewModelScope.launch { export(lastLog(), target) }

    companion object {
        private const val ASK_DOCTOR = "ask-doctor"
        private var instance: AppModel? = null

        fun of(application: Application): AppModel = instance ?: AppModel(application).also { instance = it }

        fun actionOf(remedy: Remedy?): String? = when (remedy?.type) {
            "change-setting" -> tr("Appliquer")
            "change-driver" -> tr("Changer de pilote")
            "install-redistributable" -> tr("Modules Windows")
            ASK_DOCTOR -> "Direct'Doctor"
            else -> null
        }
    }
}

fun Resolved.value(key: String): JsonPrimitive? = settings[key] as? JsonPrimitive
