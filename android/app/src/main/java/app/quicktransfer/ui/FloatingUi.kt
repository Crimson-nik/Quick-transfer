package app.quicktransfer.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quicktransfer.PaletteTokens

data class NavTabSpec(
    val index: Int,
    val label: String,
    val icon: ImageVector,
)

/**
 * Floating pill capsule navigation bar matching the rounded translucent aesthetic.
 */
@Composable
fun FloatingPillNavBar(
    selectedTab: Int,
    tokens: PaletteTokens,
    containerColor: Color,
    borderColor: Color,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tabs = remember {
        listOf(
            NavTabSpec(0, "Devices", Icons.Default.ChatBubbleOutline),
            NavTabSpec(1, "Files", Icons.Default.Folder),
            NavTabSpec(2, "Connect", Icons.Default.QrCodeScanner),
            NavTabSpec(3, "Settings", Icons.Default.Settings),
        )
    }
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 16.dp, vertical = 10.dp),
    ) {
        Surface(
            shape = RoundedCornerShape(999.dp),
            color = containerColor,
            contentColor = tokens.text,
            border = BorderStroke(1.dp, borderColor),
            shadowElevation = 14.dp,
            modifier = Modifier.fillMaxWidth().height(64.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceEvenly,
                modifier = Modifier.fillMaxSize().padding(horizontal = 6.dp),
            ) {
                tabs.forEach { item ->
                    val active = selectedTab == item.index
                    val pillBg by animateColorAsState(
                        targetValue = if (active) tokens.accent.copy(alpha = 0.22f) else Color.Transparent,
                        animationSpec = tween(180),
                        label = "navPillBg",
                    )
                    val tint by animateColorAsState(
                        targetValue = if (active) tokens.accent else tokens.muted,
                        animationSpec = tween(180),
                        label = "navPillTint",
                    )
                    val interaction = remember { MutableInteractionSource() }
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .padding(vertical = 7.dp, horizontal = 3.dp)
                            .clip(RoundedCornerShape(999.dp))
                            .background(pillBg)
                            .clickable(
                                interactionSource = interaction,
                                indication = null,
                                onClick = { onSelect(item.index) },
                            ),
                    ) {
                        Icon(
                            item.icon,
                            contentDescription = item.label,
                            tint = tint,
                            modifier = Modifier.size(20.dp),
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            item.label,
                            fontSize = 10.5.sp,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                            color = tint,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun FloatingSelectionPill(
    count: Int,
    tokens: PaletteTokens,
    borderColor: Color,
    onClear: () -> Unit,
    onSend: () -> Unit,
    sendEnabled: Boolean,
    modifier: Modifier = Modifier,
) {
    Surface(
        shape = RoundedCornerShape(999.dp),
        color = tokens.contentBg.copy(alpha = 0.96f),
        contentColor = tokens.text,
        border = BorderStroke(1.dp, tokens.accent.copy(alpha = 0.6f)),
        shadowElevation = 12.dp,
        modifier = modifier.fillMaxWidth().padding(horizontal = 4.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.padding(start = 16.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
        ) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(tokens.accent),
            ) {
                Text(
                    "$count",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    color = tokens.accentInk,
                )
            }
            Text(
                if (count == 1) "1 file selected" else "$count files selected",
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                color = tokens.text,
                modifier = Modifier.weight(1f),
            )
            TextButton(
                onClick = onClear,
                shape = RoundedCornerShape(999.dp),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text("Clear", fontSize = 12.sp, color = tokens.muted)
            }
            Button(
                enabled = sendEnabled,
                onClick = onSend,
                shape = RoundedCornerShape(999.dp),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = tokens.accent,
                    contentColor = tokens.accentInk,
                ),
            ) {
                Icon(Icons.Default.Send, contentDescription = null, modifier = Modifier.size(15.dp))
                Spacer(Modifier.width(5.dp))
                Text("Send", fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
fun PillChip(
    label: String,
    active: Boolean,
    tokens: PaletteTokens,
    borderColor: Color,
    onClick: () -> Unit,
    leadingIcon: ImageVector? = null,
) {
    Surface(
        shape = RoundedCornerShape(999.dp),
        color = if (active) tokens.accent.copy(alpha = 0.22f) else tokens.contentBg.copy(alpha = 0.55f),
        contentColor = if (active) tokens.accent else tokens.text,
        border = BorderStroke(1.dp, if (active) tokens.accent else borderColor),
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .clickable(onClick = onClick),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
        ) {
            if (leadingIcon != null) {
                Icon(
                    leadingIcon,
                    contentDescription = null,
                    tint = if (active) tokens.accent else tokens.muted,
                    modifier = Modifier.size(14.dp),
                )
            }
            Text(
                label,
                fontSize = 12.sp,
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                color = if (active) tokens.accent else tokens.text,
                maxLines = 1,
            )
        }
    }
}

@Composable
fun qtTextFieldColors(tokens: PaletteTokens): TextFieldColors =
    OutlinedTextFieldDefaults.colors(
        focusedTextColor = tokens.text,
        unfocusedTextColor = tokens.text,
        focusedLabelColor = tokens.accent,
        unfocusedLabelColor = tokens.muted,
        focusedPlaceholderColor = tokens.muted,
        unfocusedPlaceholderColor = tokens.muted,
        focusedBorderColor = tokens.accent,
        unfocusedBorderColor = tokens.border,
        cursorColor = tokens.accent,
    )

data class CategoryVisual(val icon: ImageVector, val tint: Color)

fun categoryVisual(category: String, accent: Color): CategoryVisual =
    when (category.lowercase()) {
        "images" -> CategoryVisual(Icons.Default.Image, Color(0xFF38BDF8))
        "videos" -> CategoryVisual(Icons.Default.Videocam, Color(0xFFA78BFA))
        "audio" -> CategoryVisual(Icons.Default.MusicNote, Color(0xFFFB7185))
        "documents" -> CategoryVisual(Icons.Default.Description, Color(0xFFFBBF24))
        "archives" -> CategoryVisual(Icons.Default.FolderZip, Color(0xFF34D399))
        "apps", "apks" -> CategoryVisual(Icons.Default.Android, Color(0xFF4ADE80))
        "downloads" -> CategoryVisual(Icons.Default.Download, Color(0xFF60A5FA))
        "qt_saved" -> CategoryVisual(Icons.Default.CloudDone, accent)
        "folder" -> CategoryVisual(Icons.Default.Folder, accent)
        else -> CategoryVisual(Icons.Default.InsertDriveFile, Color(0xFF94A3B8))
    }
