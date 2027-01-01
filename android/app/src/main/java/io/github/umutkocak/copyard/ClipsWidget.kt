package io.github.umutkocak.copyard

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.text.format.DateUtils
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.labelOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking

/** The last clips on the home screen. A tap copies one. */
class ClipsWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) {
            val views = RemoteViews(context.packageName, R.layout.widget)
            val items = Intent(context, WidgetItems::class.java).putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
            // Android compares intents without what is put into them.
            items.data = Uri.parse(items.toUri(Intent.URI_INTENT_SCHEME))
            @Suppress("DEPRECATION")
            views.setRemoteAdapter(R.id.clips, items)
            views.setEmptyView(R.id.clips, R.id.empty)
            val open = Intent(context, MainActivity::class.java)
            views.setOnClickPendingIntent(R.id.title, PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE))
            val copy = Intent(context, CopyReceiver::class.java)
            // Each line adds the number of its clip, so this one has to stay open for changes.
            views.setPendingIntentTemplate(R.id.clips, PendingIntent.getBroadcast(context, 1, copy, PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            manager.updateAppWidget(id, views)
        }
    }

    companion object {
        const val CLIP = "clip"

        fun refresh(context: Context) {
            val manager = AppWidgetManager.getInstance(context) ?: return
            val ids = manager.getAppWidgetIds(ComponentName(context, ClipsWidget::class.java))
            @Suppress("DEPRECATION")
            if (ids.isNotEmpty()) manager.notifyAppWidgetViewDataChanged(ids, R.id.clips)
        }
    }
}

/**
 * Copies the clip somebody tapped in the widget. Not for other apps: one in front could have clips copied here
 * and read them from the clipboard.
 */
class CopyReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getLongExtra(ClipsWidget.CLIP, 0).takeIf { it != 0L } ?: return
        val pending = goAsync()
        Clips.scope.launch {
            Clips.detail(id)?.let { Board.put(context, it.clip) }
            pending.finish()
        }
    }
}

class WidgetItems : RemoteViewsService() {
    override fun onGetViewFactory(intent: Intent): RemoteViewsFactory = Lines(applicationContext)

    private class Lines(private val context: Context) : RemoteViewsFactory {
        private var clips: List<Clip> = emptyList()

        override fun onCreate() {}

        // Android calls this on a thread of its own and waits for it.
        override fun onDataSetChanged() {
            clips = if (Prefs.hasLock) emptyList() else runBlocking { Clips.find("", Scope.All, 20).clips.filter { !it.isSecret } }
        }

        override fun onDestroy() {}

        override fun getCount() = clips.size

        override fun getViewAt(position: Int): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_line)
            val clip = clips.getOrNull(position) ?: return views
            views.setTextViewText(R.id.text, labelOf(clip).ifEmpty { context.getString(R.string.picture) })
            // Not “5 minutes ago”, because nobody would count on while the widget rests.
            val time = DateUtils.formatDateTime(context, clip.usedAt, DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_SHOW_TIME or DateUtils.FORMAT_ABBREV_ALL)
            views.setTextViewText(R.id.facts, listOfNotNull(clip.device, time).joinToString(" · "))
            views.setOnClickFillInIntent(R.id.line, Intent().putExtra(ClipsWidget.CLIP, clip.id))
            return views
        }

        override fun getLoadingView() = null

        override fun getViewTypeCount() = 1

        override fun getItemId(position: Int) = clips.getOrNull(position)?.id ?: 0

        override fun hasStableIds() = true
    }
}
