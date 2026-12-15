package app.tavren.tracklet.database

import androidx.room3.AutoMigration
import androidx.room3.ConstructedBy
import androidx.room3.Dao
import androidx.room3.Database
import androidx.room3.Entity
import androidx.room3.Index
import androidx.room3.Insert
import androidx.room3.PrimaryKey
import androidx.room3.Query
import androidx.room3.RoomDatabase
import androidx.room3.RoomDatabaseConstructor
import androidx.room3.Upsert
import kotlinx.coroutines.flow.Flow

/** One issue, shared by every list that shows it. `json` is the whole of it. */
@Entity(tableName = "issue", indices = [Index("identifier")])
internal data class IssueRecord(
    @PrimaryKey val id: String,
    val identifier: String,
    val title: String,
    val updatedAt: Long,
    val json: String
)

/** An answer kept whole: the directory, a list's order, an issue's page, the inbox. */
@Entity(tableName = "document")
internal data class DocumentRecord(@PrimaryKey val name: String, val json: String, val keptAt: Long)

/** A change waiting to be sent, in the order they were made. */
@Entity(tableName = "pending", indices = [Index(value = ["id"], unique = true)])
internal data class PendingRecord(@PrimaryKey(autoGenerate = true) val seq: Long = 0, val id: String, val json: String)

/** What a file waiting to be sent holds. */
@Entity(tableName = "file")
internal class FileRecord(@PrimaryKey val id: String, val bytes: ByteArray)

@Dao
internal interface TrackletDao {
    @Upsert
    suspend fun putFile(file: FileRecord)

    @Query("SELECT * FROM file WHERE id = :id")
    suspend fun file(id: String): FileRecord?

    @Query("DELETE FROM file WHERE id = :id")
    suspend fun removeFile(id: String)

    @Query("SELECT * FROM document WHERE name = :name")
    fun document(name: String): Flow<DocumentRecord?>

    @Query("SELECT keptAt FROM document WHERE name = :name")
    suspend fun keptAt(name: String): Long?

    @Query("SELECT * FROM document WHERE name = :name")
    suspend fun readDocument(name: String): DocumentRecord?

    @Upsert
    suspend fun put(document: DocumentRecord)

    @Query("SELECT * FROM document WHERE name LIKE :pattern")
    suspend fun documents(pattern: String): List<DocumentRecord>

    @Query("UPDATE document SET keptAt = 0 WHERE name = :name")
    suspend fun outdate(name: String)

    @Query("UPDATE document SET keptAt = 0 WHERE name LIKE :pattern")
    suspend fun outdateAll(pattern: String)

    @Query("DELETE FROM document WHERE name IN (:names)")
    suspend fun removeDocuments(names: List<String>)

    @Query("DELETE FROM issue WHERE id IN (:ids)")
    suspend fun removeIssues(ids: List<String>)

    @Query("SELECT * FROM issue WHERE id IN (:ids)")
    fun issues(ids: List<String>): Flow<List<IssueRecord>>

    @Query("SELECT * FROM issue WHERE id IN (:ids)")
    suspend fun readIssues(ids: List<String>): List<IssueRecord>

    @Query("SELECT * FROM issue WHERE id = :name OR identifier = :name LIMIT 1")
    fun issue(name: String): Flow<IssueRecord?>

    @Upsert
    suspend fun putIssues(issues: List<IssueRecord>)

    @Query(
        "SELECT * FROM issue WHERE identifier LIKE :pattern ESCAPE '!' OR title LIKE :pattern ESCAPE '!' " +
            "ORDER BY updatedAt DESC LIMIT :limit"
    )
    suspend fun search(pattern: String, limit: Int): List<IssueRecord>

    @Query("SELECT * FROM pending ORDER BY seq")
    fun pending(): Flow<List<PendingRecord>>

    @Insert
    suspend fun add(change: PendingRecord)

    @Query("DELETE FROM pending WHERE id = :id")
    suspend fun remove(id: String)
}

@Database(
    entities = [IssueRecord::class, DocumentRecord::class, PendingRecord::class, FileRecord::class],
    version = 2,
    autoMigrations = [AutoMigration(from = 1, to = 2)]
)
@ConstructedBy(TrackletDatabaseConstructor::class)
internal abstract class TrackletDatabase : RoomDatabase() {
    abstract fun dao(): TrackletDao
}

// Room writes the actual object of each platform.
@Suppress("KotlinNoActualForExpect")
internal expect object TrackletDatabaseConstructor : RoomDatabaseConstructor<TrackletDatabase> {
    override fun initialize(): TrackletDatabase
}
