package app.tavren.tracklet.database

import org.koin.core.module.Module

/** Gives a [LocalStores]. Android needs the application's context from Koin. */
expect val databaseModule: Module
