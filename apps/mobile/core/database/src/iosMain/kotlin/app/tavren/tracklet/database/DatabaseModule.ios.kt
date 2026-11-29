package app.tavren.tracklet.database

import androidx.room3.Room
import kotlinx.cinterop.ExperimentalForeignApi
import org.koin.core.module.Module
import org.koin.dsl.module
import platform.Foundation.NSApplicationSupportDirectory
import platform.Foundation.NSFileManager
import platform.Foundation.NSNumber
import platform.Foundation.NSURL
import platform.Foundation.NSURLIsExcludedFromBackupKey
import platform.Foundation.NSUserDomainMask
import platform.Foundation.numberWithBool

/**
 * The databases live in a folder of their own under Application Support, left out of backups: what
 * they hold comes from the server.
 */
@OptIn(ExperimentalForeignApi::class)
private class IosStores : LocalStores {
    private val files = NSFileManager.defaultManager

    private val folder: String by lazy {
        val support = files.URLsForDirectory(NSApplicationSupportDirectory, NSUserDomainMask).first() as NSURL
        val own = checkNotNull(support.URLByAppendingPathComponent("databases", isDirectory = true))
        files.createDirectoryAtURL(own, withIntermediateDirectories = true, attributes = null, error = null)
        own.setResourceValue(NSNumber.numberWithBool(true), forKey = NSURLIsExcludedFromBackupKey, error = null)
        checkNotNull(own.path)
    }

    override fun open(name: String): LocalStore = Room.databaseBuilder<TrackletDatabase>("$folder/$name.db").store()

    override suspend fun delete(name: String) {
        // SQLite keeps its journal beside the file.
        listOf("", "-wal", "-shm").forEach { files.removeItemAtPath("$folder/$name.db$it", error = null) }
    }
}

actual val databaseModule: Module = module {
    single<LocalStores> { IosStores() }
}
