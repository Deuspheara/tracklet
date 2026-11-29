package app.tavren.tracklet.database

import android.content.Context
import androidx.room3.Room
import org.koin.android.ext.koin.androidContext
import org.koin.core.module.Module
import org.koin.dsl.module

private class AndroidStores(private val context: Context) : LocalStores {
    override fun open(name: String): LocalStore = Room.databaseBuilder<TrackletDatabase>(
        context,
        context.getDatabasePath("$name.db").absolutePath
    ).store()

    override suspend fun delete(name: String) {
        context.deleteDatabase("$name.db")
    }
}

actual val databaseModule: Module = module {
    single<LocalStores> { AndroidStores(androidContext()) }
}
