package app.quicktransfer.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quicktransfer.PaletteTokens
import app.quicktransfer.data.TransferJobItem
import app.quicktransfer.data.TransferProgressState
import app.quicktransfer.util.FileActions
import java.util.Locale

@Composable
fun TransfersDialog(
    tokens: PaletteTokens,
    borderColor: Color,
    liveTransfers: List<TransferProgressState>,
    jobs: List<TransferJobItem>,
    onCancelLive: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = tokens.contentBg,
        titleContentColor = tokens.text,
        textContentColor = tokens.text,
        title = { Text("Transfers", fontWeight = FontWeight.Bold, color = tokens.text) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                if (liveTransfers.isNotEmpty()) {
                    Text("Live Now", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = tokens.accent)
                    liveTransfers.forEach { t ->
                        val frac = if (t.totalBytes > 0L) (t.bytesDone.toFloat() / t.totalBytes.toFloat()).coerceIn(0f, 1f) else 1f
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = tokens.windowBg.copy(alpha = 0.6f),
                            contentColor = tokens.text,
                            border = BorderStroke(1.dp, tokens.accent.copy(alpha = 0.5f)),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(t.filename, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.weight(1f))
                                    if (!t.done && t.direction == "send") {
                                        IconButton(modifier = Modifier.size(22.dp), onClick = { onCancelLive(t.jobId) }) {
                                            Icon(Icons.Default.Close, contentDescription = "Pause", modifier = Modifier.size(14.dp))
                                        }
                                    }
                                }
                                LinearProgressIndicator(
                                    progress = { frac },
                                    color = if (t.done) Color(0xFF14B87A) else tokens.accent,
                                    trackColor = borderColor,
                                    modifier = Modifier.fillMaxWidth().height(5.dp).clip(RoundedCornerShape(999.dp)),
                                )
                                Text(
                                    "${FileActions.formatBytes(t.bytesDone)} / ${FileActions.formatBytes(t.totalBytes)}",
                                    fontSize = 11.sp,
                                    color = tokens.muted,
                                )
                            }
                        }
                    }
                }
                Text("Recent History", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = tokens.muted)
                if (jobs.isEmpty()) {
                    Text("No transfers recorded yet.", fontSize = 12.sp, color = tokens.muted)
                } else {
                    LazyColumn(
                        modifier = Modifier.heightIn(max = 260.dp).fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        items(jobs, key = { it.jobId }) { j ->
                            val pct = if (j.totalBytes > 0L) ((j.bytesVerified * 100L) / j.totalBytes).coerceIn(0, 100) else 100
                            Surface(
                                shape = RoundedCornerShape(10.dp),
                                color = tokens.windowBg.copy(alpha = 0.45f),
                                contentColor = tokens.text,
                                border = BorderStroke(1.dp, borderColor),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(j.relPath, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                                        Text(
                                            "${j.direction.uppercase(Locale.US)} · ${j.peerName} · $pct% · ${j.status}",
                                            fontSize = 10.5.sp,
                                            color = tokens.muted,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Close") }
        },
    )
}
