package app.tavren.tracklet.feature.issues.page

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueActions
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.Media
import app.tavren.tracklet.data.ModerationRepository
import app.tavren.tracklet.data.SessionRepository

/** What an issue's page is made from. */
class PageSources(
    val issues: IssueRepository,
    val directory: DirectoryRepository,
    val actions: IssueActions,
    val media: Media,
    val announcements: Announcements,
    val session: SessionRepository,
    val browse: BrowseRepository,
    val moderation: ModerationRepository
)
