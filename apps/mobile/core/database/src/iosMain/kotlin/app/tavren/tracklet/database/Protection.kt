package app.tavren.tracklet.database

import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.coroutines.CompletableDeferred
import platform.Foundation.NSFileManager
import platform.Foundation.NSFileProtectionComplete
import platform.Foundation.NSFileProtectionKey
import platform.Foundation.NSNotificationCenter
import platform.UIKit.UIApplicationProtectedDataDidBecomeAvailable

/**
 * Seal `path` and everything in it while the phone is locked. What is made in a folder afterwards
 * takes the folder's protection. `seal` is replaced by the tests: a simulator keeps no protection.
 */
fun protectWhileLocked(path: String, seal: (String) -> Unit = ::sealOne) {
    val within = NSFileManager.defaultManager.subpathsAtPath(path).orEmpty().map { "$path/$it" }
    (listOf(path) + within).forEach(seal)
}

@OptIn(ExperimentalForeignApi::class)
private fun sealOne(path: String) {
    NSFileManager.defaultManager.setAttributes(
        mapOf(NSFileProtectionKey to NSFileProtectionComplete),
        ofItemAtPath = path,
        error = null
    )
}

/** Return once `available` says so, asking again each time the system says the phone was unlocked. */
internal suspend fun awaitProtectedData(available: () -> Boolean) {
    val center = NSNotificationCenter.defaultCenter
    val unlocked = CompletableDeferred<Unit>()
    // Listening before asking, so that an unlock between the two is not missed.
    val listener = center.addObserverForName(UIApplicationProtectedDataDidBecomeAvailable, null, null) {
        unlocked.complete(Unit)
    }
    try {
        if (!available()) unlocked.await()
    } finally {
        center.removeObserver(listener)
    }
}
