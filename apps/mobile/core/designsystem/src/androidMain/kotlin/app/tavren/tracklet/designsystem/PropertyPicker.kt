/** The choices of each property of an issue, as the issue page and the new issue sheet offer them. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.OptionMark
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.propertyOptions
import app.tavren.tracklet.presentation.searched
import app.tavren.tracklet.presentation.several

/**
 * The options of `property` for `issue`. A choice is reported and the card closed; labels are
 * several, so their card stays until it is closed.
 */
@Composable
fun PropertyPicker(
    property: IssueProperty,
    issue: Issue,
    directory: Directory,
    onEdit: (IssueEdit) -> Unit,
    onClose: () -> Unit,
    /** The milestones of the issue's project, for that property. */
    milestones: List<Milestone> = emptyList()
) {
    var words by remember(property) { mutableStateOf("") }
    var dating by remember(property) { mutableStateOf(false) }
    val clock = LocalWallClock.current
    if (dating) {
        DateCard(
            issue.dueOn ?: clock.today(),
            {
                onEdit(IssueEdit.Due(it))
                onClose()
            },
            onClose
        )
        return
    }
    PickerCard(
        property.title,
        onClose,
        search = if (property.searched) PickerSearch(words, { words = it }, SharedWords.listSearch) else null
    ) {
        val options = propertyOptions(property, issue, directory, words, milestones, clock.today())
        items(options.size, key = { options[it].key }) { index ->
            val option = options[index]
            PickerRow(
                option.title,
                option.selected,
                {
                    val edit = option.edit
                    if (edit == null) {
                        dating = true
                    } else {
                        onEdit(edit)
                        if (!property.several) onClose()
                    }
                },
                { Leading(option.mark) },
                detail = option.detail
            )
        }
    }
}

/**
 * The options of `property` for `issue` as the card beside a menu's line holds them: a search when
 * the property is searched, then the choices. A choice is reported, and `onDone` follows it unless
 * the property takes several.
 */
@Composable
fun ColumnScope.PropertyChoices(
    property: IssueProperty,
    issue: Issue,
    directory: Directory,
    onEdit: (IssueEdit) -> Unit,
    onDone: () -> Unit
) {
    var words by remember(property) { mutableStateOf("") }
    val clock = LocalWallClock.current
    val style = popoverStyle(LocalLook.current)
    if (property.searched) PopoverSearch(PickerSearch(words, { words = it }, "${property.title}…"), style)
    PopoverList {
        val options = propertyOptions(property, issue, directory, words, emptyList(), clock.today())
        items(options.size, key = { options[it].key }) { index ->
            val option = options[index]
            val edit = option.edit
            PickerRow(
                option.title,
                option.selected,
                {
                    if (edit != null) {
                        onEdit(edit)
                        if (!property.several) onDone()
                    }
                },
                { Leading(option.mark) },
                detail = option.detail
            )
        }
    }
}

@Composable
private fun Leading(mark: OptionMark) {
    when (mark) {
        is OptionMark.Status -> StatusGlyph(mark.kind, mark.name)
        is OptionMark.Urgency -> PriorityGlyph(mark.priority)
        is OptionMark.Who -> Avatar(mark.person, size = 22.dp)
        is OptionMark.Colour -> Dot(mark.color)
        is OptionMark.Of -> Mark(glyphOf(mark.property), mark.color)
    }
}

private fun glyphOf(property: IssueProperty): ImageVector = when (property) {
    IssueProperty.Assignee -> TrackletIcons.Person
    IssueProperty.Agent -> TrackletIcons.Agent
    IssueProperty.Project -> TrackletIcons.Projects
    IssueProperty.Cycle -> TrackletIcons.Cycle
    IssueProperty.Due -> TrackletIcons.Calendar
    else -> TrackletIcons.Estimate
}

/** A glyph that stands for an option, in the option's colour when it has one. */
@Composable
private fun Mark(image: ImageVector, color: String? = null) {
    Icon(
        image,
        contentDescription = null,
        tint = color?.let(::colorOf) ?: Tracklet.colors.textTertiary,
        modifier = Modifier.size(20.dp)
    )
}

/** A label's colour as a dot. */
@Composable
fun Dot(color: String) = Dot(colorOf(color))

@Composable
fun Dot(color: Color) {
    Box(Modifier.size(10.dp).background(color, CircleShape))
}
