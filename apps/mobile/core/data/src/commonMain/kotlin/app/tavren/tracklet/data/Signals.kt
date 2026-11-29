package app.tavren.tracklet.data

import kotlinx.coroutines.flow.MutableStateFlow

/** Two things the data layer's parts tell each other. */
class Signals {
    /** Whether the app is in front. Behind, it starts nothing on the network. */
    val inFront = MutableStateFlow(true)

    /**
     * Whether every change on the server reaches the phone as it happens, so that what was kept
     * and not marked old still holds.
     */
    val followed = MutableStateFlow(false)
}
