package io.github.umutkocak.copyard.core

import android.Manifest
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.MediaStore
import androidx.core.content.ContextCompat
import androidx.core.content.getSystemService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * Takes in every screenshot as a clip, if the user wants that. Nothing runs for it: Android starts a job when
 * there is a new picture, and what it missed comes in when Copyard opens. Only the folder for screenshots is
 * looked at, although Android has no smaller permission than the one for all pictures.
 */
object Shots {
    private const val JOB = 1
    private val one = Mutex()

    /** What Android asks the user for. The second one lets them choose single pictures, which is not enough here. */
    val permissions: Array<String> = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES)
        else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    }

    fun isAllowed(context: Context) = ContextCompat.checkSelfPermission(context, permissions[0]) == PackageManager.PERMISSION_GRANTED

    /** From now on. What was there before stays in the gallery. */
    fun change(context: Context, on: Boolean) {
        Prefs.lastShot = System.currentTimeMillis() / 1_000 to 0L
        Prefs.changeTakesShots(on)
        val state = if (on) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
        context.packageManager.setComponentEnabledSetting(ComponentName(context, ShotsStart::class.java), state, PackageManager.DONT_KILL_APP)
        if (on) watch(context) else context.getSystemService<JobScheduler>()?.cancel(JOB)
    }

    /**
     * Asks Android to start the job with the next new picture. That holds only once, and not after a restart.
     * `isOver` says that the job has done its work. Otherwise one that is there is left alone, because asking
     * again would end it.
     */
    fun watch(context: Context, isOver: Boolean = false) {
        if (!Prefs.takesShots || !isAllowed(context)) return
        val jobs = context.getSystemService<JobScheduler>() ?: return
        if (!isOver && jobs.getPendingJob(JOB) != null) return
        val pictures = JobInfo.TriggerContentUri(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, JobInfo.TriggerContentUri.FLAG_NOTIFY_FOR_DESCENDANTS)
        val job = JobInfo.Builder(JOB, ComponentName(context, ShotsJob::class.java)).addTriggerContentUri(pictures).setTriggerContentUpdateDelay(300).setTriggerContentMaxDelay(1_500)
        runCatching { jobs.schedule(job.build()) }
    }

    /** Takes in what is new. Returns whether there was something. */
    suspend fun take(context: Context): Boolean = withContext(Dispatchers.IO) {
        if (!Prefs.takesShots || !isAllowed(context)) return@withContext false
        one.withLock {
            var hasNew = false
            for ((id, time) in runCatching { find(context) }.getOrDefault(emptyList())) {
                val png = Board.read(context, ContentUris.withAppendedId(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id))
                // It may still be on its way to the disk. The next look finds it.
                if (png == null && System.currentTimeMillis() / 1_000 - time < 30) break
                if (png != null && Clips.addPicture(png, null) != null) hasNew = true
                Prefs.lastShot = time to id
            }
            hasNew
        }
    }

    /** The number and the time of every screenshot after the last one, the oldest first. */
    private fun find(context: Context): List<Pair<Long, Long>> {
        val (time, id) = Prefs.lastShot
        val pictures = MediaStore.Images.Media._ID
        val added = MediaStore.Images.Media.DATE_ADDED
        // Phones have the folder in different places, but all call it the same.
        val isShot = "${MediaStore.Images.Media.RELATIVE_PATH} LIKE '%Screenshot%'"
        val isNew = "($added > ? OR ($added = ? AND $pictures > ?)) AND ${MediaStore.Images.Media.IS_PENDING} = 0"
        val found = mutableListOf<Pair<Long, Long>>()
        context.contentResolver.query(
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
            arrayOf(pictures, added),
            "$isNew AND $isShot",
            arrayOf("$time", "$time", "$id"),
            "$added, $pictures",
        )?.use { while (it.moveToNext()) found += it.getLong(0) to it.getLong(1) }
        return found
    }
}

/** Android starts it after something has changed among the pictures. */
class ShotsJob : JobService() {
    override fun onStartJob(job: JobParameters): Boolean {
        Clips.scope.launch {
            if (Shots.take(this@ShotsJob)) Presence.visit(this@ShotsJob)
            Shots.watch(this@ShotsJob, isOver = true)
            jobFinished(job, false)
        }
        return true
    }

    override fun onStopJob(job: JobParameters) = true
}

/** After a restart of the phone or an update, Android has forgotten what it should look for. */
class ShotsStart : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) Shots.watch(context)
    }
}
