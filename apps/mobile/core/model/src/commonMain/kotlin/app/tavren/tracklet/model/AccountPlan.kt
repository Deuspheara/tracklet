package app.tavren.tracklet.model

/** What a person's account includes and how much of it is left. The apps only show it. */
data class AccountPlan(
    val tier: Tier,
    /** AI credits that may still be spent; can be more than one month's. */
    val creditsLeft: Long,
    val monthlyCredits: Long,
    val storageUsed: Long,
    /** Null: no limit. */
    val storageLimit: Long?
) {
    /** Free, one's own plan, or a seat a workspace gives. */
    enum class Tier { Free, Individual, Team }
}
