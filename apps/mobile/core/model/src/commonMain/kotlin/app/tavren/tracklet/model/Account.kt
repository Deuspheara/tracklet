package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** The signed-in person. */
@Serializable
data class Account(val id: String, val name: String, val email: String)

/** A workspace the person belongs to. */
@Serializable
data class WorkspaceRef(val id: String, val name: String, val slug: String)

/** What the server answers to a sign-in. */
data class Session(val account: Account, val workspaces: List<WorkspaceRef>)

/** What this installed app is, as it tells the server. */
data class AppInfo(
    /** The released version, such as `1.4.0`. */
    val version: String,
    /** What the phone is called in the list of signed-in devices. */
    val device: String
)

/** One place the person is signed in. */
data class Device(
    val id: String,
    /** The phone's name; empty for a browser or the desktop app. */
    val name: String,
    /** Milliseconds. */
    val createdAt: Long,
    val usedAt: Long?,
    /** The session this app uses. */
    val current: Boolean
)

/** How a server lets people sign in. */
data class SignInOptions(
    val devSignIn: Boolean,
    /** The server mails six digits; one that does not mails letters too. */
    val digitCodes: Boolean = false
)
