package app.tavren.tracklet.designsystem

import androidx.compose.foundation.Indication
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import app.tavren.tracklet.designsystem.generated.TrackletColors

/** What a press looks like: Material's ripple. */
@Composable
internal fun pressIndication(colors: TrackletColors): Indication = ripple(color = colors.text)
