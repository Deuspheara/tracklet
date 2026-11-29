package app.tavren.tracklet.designsystem

import androidx.compose.ui.autofill.ContentType

/** What the system may offer to fill a field with. */
enum class Autofill {
    Email,

    /** The code of a mail that just arrived. */
    EmailCode
}

/** The field's kind as the platform's autofill service reads it. */
internal fun contentTypeOf(autofill: Autofill): ContentType = when (autofill) {
    Autofill.Email -> ContentType.EmailAddress

    // The first hint names the mailbox; services that only know text messages still offer it.
    Autofill.EmailCode -> ContentType("emailOTPCode") + ContentType.SmsOtpCode
}
