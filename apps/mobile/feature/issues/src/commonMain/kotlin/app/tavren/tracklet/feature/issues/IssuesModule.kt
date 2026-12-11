package app.tavren.tracklet.feature.issues

import app.tavren.tracklet.feature.issues.agent.AgentViewModel
import app.tavren.tracklet.feature.issues.archive.ArchiveViewModel
import app.tavren.tracklet.feature.issues.csvimport.ImportViewModel
import app.tavren.tracklet.feature.issues.cycles.CycleCourseViewModel
import app.tavren.tracklet.feature.issues.cycles.CyclesViewModel
import app.tavren.tracklet.feature.issues.dashboards.DashboardsViewModel
import app.tavren.tracklet.feature.issues.describe.DescriptionViewModel
import app.tavren.tracklet.feature.issues.documents.DocumentsViewModel
import app.tavren.tracklet.feature.issues.initiatives.InitiativesViewModel
import app.tavren.tracklet.feature.issues.list.InsightsViewModel
import app.tavren.tracklet.feature.issues.list.IssueListViewModel
import app.tavren.tracklet.feature.issues.list.ListSources
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.page.IssuePageViewModel
import app.tavren.tracklet.feature.issues.page.PageSources
import app.tavren.tracklet.feature.issues.project.ProjectViewModel
import app.tavren.tracklet.feature.issues.timeline.TimelineViewModel
import app.tavren.tracklet.feature.issues.triage.TriageViewModel
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val issuesModule = module {
    factory { ListSources(get(), get(), get(), get(), get(), get()) }
    viewModel { (subject: ListSubject) -> IssueListViewModel(subject, get()) }
    viewModel { InsightsViewModel(get()) }
    viewModel { CyclesViewModel(get(), get(), get(), get()) }
    viewModel { CycleCourseViewModel(get()) }
    viewModel { InitiativesViewModel(get(), get(), get(), get()) }
    viewModel { DocumentsViewModel(get(), get(), get()) }
    viewModel { AgentViewModel(get(), get()) }
    viewModel { TriageViewModel(get(), get(), get()) }
    viewModel { ImportViewModel(get(), get(), get(), get()) }
    viewModel { ArchiveViewModel(get(), get(), get()) }
    viewModel { DashboardsViewModel(get(), get(), get(), get(), get()) }
    viewModel { TimelineViewModel(get(), get(), get(), get()) }
    viewModel { (id: String) -> ProjectViewModel(id, get(), get(), get()) }
    factory { PageSources(get(), get(), get(), get(), get(), get(), get(), get()) }
    viewModel { (name: String) -> DescriptionViewModel(name, get(), get(), get()) }
    // The page is told which issue it shows.
    viewModel { (name: String) -> IssuePageViewModel(name, get()) }
}
