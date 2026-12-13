/** A person's credits and storage as `GET /me/billing` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.AccountPlan
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
internal data class AccountPlanDto(
    /** Off: the server limits nothing, and the other fields say nothing. */
    val enabled: Boolean,
    val plan: Boolean,
    val seat: Boolean = false,
    @SerialName("credits_left") val creditsLeft: Long,
    @SerialName("monthly_credits") val monthlyCredits: Long,
    @SerialName("storage_used_bytes") val storageUsed: Long,
    @SerialName("storage_limit_bytes") val storageLimit: Long? = null
) {
    fun toModel(): AccountPlan? = if (!enabled) {
        null
    } else {
        val tier = when {
            seat -> AccountPlan.Tier.Team
            plan -> AccountPlan.Tier.Individual
            else -> AccountPlan.Tier.Free
        }
        AccountPlan(tier, creditsLeft, monthlyCredits, storageUsed, storageLimit)
    }
}
