package app.tavren.tracklet.database

import androidx.room3.Room
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.koin.core.module.Module
import org.koin.dsl.module
import platform.Foundation.NSApplicationSupportDirectory
import platform.Foundation.NSFileManager
import platform.Foundation.NSNumber
import platform.Foundation.NSURL
import platform.Foundation.NSURLIsExcludedFromBackupKey
import platform.Foundation.NSUserDomainMask
import platform.Foundation.numberWithBool
import platform.UIKit.UIApplication

/**
 * The databases live in a folder of their own under Application Support, left out of backups: what
 * they hold comes from the server. Nothing in it can be read while the phone is locked.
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

    override suspend fun awaitReadable() = withContext(Dispatchers.Main.immediate) {
        awaitProtectedData { UIApplication.sharedApplication.protectedDataAvailable }
    }

    override fun open(name: String): LocalStore {
        // Also what an earlier version of the app left there.
        protectWhileLocked(folder)
        return Room.databaseBuilder<TrackletDatabase>("$folder/$name.db").store()
    }

    override suspend fun delete(name: String) {
        // SQLite keeps its journal beside the file.
        listOf("", "-wal", "-shm").forEach { files.removeItemAtPath("$folder/$name.db$it", error = null) }
    }
}

actual val databaseModule: Module = module {
    single<LocalStores> { IosStores() }
}
