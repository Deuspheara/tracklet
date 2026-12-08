package app.tavren.tracklet.data

import app.tavren.tracklet.model.TextDraft
import kotlin.test.Test
import kotlin.test.assertNull
import kotlinx.coroutines.test.runTest

class DraftsTest {
    @Test
    fun signedOutThereIsNoDraftAndNothingIsKept() = runTest {
        val drafts = DefaultDrafts(Places(FakeStores()))
        drafts.keepText("description:1", TextDraft("half a thought", "v1"))
        assertNull(drafts.text("description:1"))
    }
}
