/** The account's plan and what is left of it, to read only. */
package app.tavren.tracklet.feature.settings

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.presentation.fileSize

@Composable
internal fun AccountPlan.Tier.label(): String = stringResource(
    when (this) {
        AccountPlan.Tier.Free -> R.string.phone_settings_planFree
        AccountPlan.Tier.Individual -> R.string.phone_settings_planIndividual
        AccountPlan.Tier.Team -> R.string.phone_settings_planTeam
    }
)

@Composable
internal fun SubscriptionPage(state: SettingsState) {
    val plan = state.plan ?: return
    val stored = plan.storageLimit?.let {
        stringResource(R.string.phone_settings_storageOf, fileSize(plan.storageUsed), fileSize(it))
    } ?: fileSize(plan.storageUsed)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
        item(key = "plan") {
            ValueRow(stringResource(R.string.phone_settings_plan), plan.tier.label(), null, onClick = null)
        }
        item(key = "left") {
            ValueRow(stringResource(R.string.phone_settings_creditsLeft), "${plan.creditsLeft}", null, onClick = null)
        }
        item(key = "monthly") {
            ValueRow(
                stringResource(R.string.phone_settings_creditsMonthly),
                "${plan.monthlyCredits}",
                null,
                onClick = null
            )
        }
        item(key = "storage") {
            ValueRow(stringResource(R.string.phone_settings_storage), stored, null, onClick = null)
        }
    }
}
