package app.quicktransfer.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quicktransfer.PaletteTokens
import app.quicktransfer.util.FileActions
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

data class MeterSegmentItem(
    val label: String,
    val bytes: Long,
    val color: Color,
)

/**
 * Spring-animated 48-segment dial inspired by the React Bits ContextMeter component.
 */
@Composable
fun AndroidContextMeter(
    title: String,
    limitBytes: Long,
    items: List<MeterSegmentItem>,
    tokens: PaletteTokens,
    borderColor: Color,
    defaultOpen: Boolean = false,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(defaultOpen) }
    val safeLimit = limitBytes.coerceAtLeast(1L)
    val total = items.sumOf { it.bytes.coerceAtLeast(0L) }
    val pct = ((total.toDouble() / safeLimit.toDouble()) * 100.0).toInt().coerceIn(0, 999)
    val dialSize by animateDpAsState(
        targetValue = if (open) 68.dp else 38.dp,
        animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMediumLow),
        label = "cmDial",
    )
    val emptyColor = tokens.muted.copy(alpha = 0.22f)

    val ends = remember(items, safeLimit) {
        var acc = 0L
        items.map {
            acc += it.bytes.coerceAtLeast(0L)
            acc.toDouble() / safeLimit.toDouble()
        }
    }

    Surface(
        shape = RoundedCornerShape(24.dp),
        color = tokens.contentBg.copy(alpha = 0.78f),
        contentColor = tokens.text,
        border = BorderStroke(1.dp, borderColor),
        modifier = modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).clickable { open = !open },
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(contentAlignment = Alignment.Center, modifier = Modifier.size(dialSize)) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val segments = 48
                        val cx = size.width / 2f
                        val cy = size.height / 2f
                        val outerR = size.minDimension / 2f - 2f
                        val innerR = outerR * (if (open) 0.76f else 0.7f)
                        for (i in 0 until segments) {
                            val pos = (i + 0.5) / segments
                            val owner = ends.indexOfFirst { it > pos }
                            val segColor = if (owner >= 0) items[owner].color else emptyColor
                            val angleRad = ((i.toDouble() / segments) * 2.0 * PI) - PI / 2.0
                            val sx = cx + (cos(angleRad) * innerR).toFloat()
                            val sy = cy + (sin(angleRad) * innerR).toFloat()
                            val ex = cx + (cos(angleRad) * outerR).toFloat()
                            val ey = cy + (sin(angleRad) * outerR).toFloat()
                            drawLine(
                                color = segColor,
                                start = Offset(sx, sy),
                                end = Offset(ex, ey),
                                strokeWidth = if (open) 5f else 3.5f,
                                cap = StrokeCap.Round,
                            )
                        }
                    }
                    if (open) {
                        Text("$pct%", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = tokens.text)
                    }
                }
                Column(Modifier.weight(1f)) {
                    Text(title, fontWeight = FontWeight.SemiBold, fontSize = 14.sp, color = tokens.text)
                    Text(
                        "${FileActions.formatBytes(total)} / ${FileActions.formatBytes(safeLimit)} ($pct%)",
                        fontSize = 11.5.sp,
                        color = tokens.muted,
                    )
                }
                Icon(
                    if (open) Icons.Default.ExpandLess else Icons.Default.ExpandMore,
                    contentDescription = if (open) "Collapse" else "Expand",
                    tint = tokens.muted,
                )
            }
            AnimatedVisibility(
                visible = open,
                enter = fadeIn() + expandVertically(),
                exit = fadeOut() + shrinkVertically(),
            ) {
                Column(
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.padding(top = 12.dp),
                ) {
                    items.forEach { item ->
                        val frac by animateFloatAsState(
                            targetValue = (item.bytes.toFloat() / safeLimit.toFloat()).coerceIn(0f, 1f),
                            animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMediumLow),
                            label = "cmBar",
                        )
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Box(modifier = Modifier.size(9.dp).clip(CircleShape).background(item.color))
                            Text(item.label, fontSize = 12.sp, color = tokens.text, modifier = Modifier.weight(1f))
                            Box(
                                modifier = Modifier
                                    .width(72.dp)
                                    .height(5.dp)
                                    .clip(RoundedCornerShape(999.dp))
                                    .background(emptyColor),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxHeight()
                                        .fillMaxWidth(frac)
                                        .clip(RoundedCornerShape(999.dp))
                                        .background(item.color),
                                )
                            }
                            Text(
                                FileActions.formatBytes(item.bytes),
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Medium,
                                color = tokens.muted,
                            )
                        }
                    }
                    val avail = (safeLimit - total).coerceAtLeast(0L)
                    Row(
                        horizontalArrangement = Arrangement.SpaceBetween,
                        modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
                    ) {
                        Text("Available", fontSize = 11.5.sp, color = tokens.muted)
                        Text(FileActions.formatBytes(avail), fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, color = tokens.text)
                    }
                }
            }
        }
    }
}
