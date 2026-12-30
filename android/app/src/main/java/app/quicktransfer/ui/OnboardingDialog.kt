package app.quicktransfer.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quicktransfer.PaletteTokens

/**
 * First-run Android permission wizard inspired by AgentGate (tilting amber folder + clean action pills).
 */
@Composable
fun PermissionsOnboardingDialog(
    tokens: PaletteTokens,
    borderColor: Color,
    hasAllFilesAccess: Boolean,
    hasNotifPerm: Boolean,
    batteryUnrestricted: Boolean,
    onRequestAllFiles: () -> Unit,
    onRequestNotif: () -> Unit,
    onRequestBattery: () -> Unit,
    onDone: () -> Unit,
) {
    val allReady = hasAllFilesAccess && hasNotifPerm && batteryUnrestricted
    val tilt by animateFloatAsState(
        targetValue = if (allReady) 0f else -8f,
        animationSpec = spring(dampingRatio = 0.5f, stiffness = Spring.StiffnessMediumLow),
        label = "folderTilt",
    )

    AlertDialog(
        onDismissRequest = onDone,
        shape = RoundedCornerShape(28.dp),
        containerColor = tokens.contentBg,
        titleContentColor = tokens.text,
        textContentColor = tokens.text,
        title = {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(46.dp)
                        .rotate(tilt)
                        .clip(RoundedCornerShape(14.dp))
                        .background(Color(0xFFFFBF4A).copy(alpha = 0.22f)),
                ) {
                    Icon(Icons.Default.FolderOpen, contentDescription = null, tint = Color(0xFFFFBF4A), modifier = Modifier.size(26.dp))
                }
                Column {
                    Text("Quick Setup", fontWeight = FontWeight.Bold, fontSize = 18.sp)
                    Text("Grant once for seamless transfers", fontSize = 11.5.sp, color = tokens.muted)
                }
            }
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                PermRow(
                    title = "All Files Access",
                    subtitle = "Browse WhatsApp, Downloads & save fast",
                    granted = hasAllFilesAccess,
                    tokens = tokens,
                    borderColor = borderColor,
                    onAllow = onRequestAllFiles,
                )
                PermRow(
                    title = "Notifications",
                    subtitle = "Keep background transfers visible",
                    granted = hasNotifPerm,
                    tokens = tokens,
                    borderColor = borderColor,
                    onAllow = onRequestNotif,
                )
                PermRow(
                    title = "Unrestricted Battery",
                    subtitle = "Prevent Android pausing big files",
                    granted = batteryUnrestricted,
                    tokens = tokens,
                    borderColor = borderColor,
                    onAllow = onRequestBattery,
                )
            }
        },
        confirmButton = {
            Button(
                shape = RoundedCornerShape(999.dp),
                onClick = onDone,
            ) {
                Text(if (allReady) "Let's Go" else "Continue")
            }
        },
        dismissButton = {
            if (!allReady) {
                TextButton(shape = RoundedCornerShape(999.dp), onClick = onDone) { Text("Skip") }
            }
        },
    )
}

@Composable
private fun PermRow(
    title: String,
    subtitle: String,
    granted: Boolean,
    tokens: PaletteTokens,
    borderColor: Color,
    onAllow: () -> Unit,
) {
    Surface(
        shape = RoundedCornerShape(18.dp),
        color = tokens.windowBg.copy(alpha = 0.5f),
        contentColor = tokens.text,
        border = BorderStroke(1.dp, if (granted) Color(0xFF14B87A).copy(alpha = 0.5f) else borderColor),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
        ) {
            Column(Modifier.weight(1f)) {
                Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                Text(subtitle, fontSize = 11.sp, color = tokens.muted)
            }
            if (granted) {
                Surface(shape = CircleShape, color = Color(0xFF14B87A).copy(alpha = 0.2f)) {
                    Icon(
                        Icons.Default.CheckCircle,
                        contentDescription = "Granted",
                        tint = Color(0xFF14B87A),
                        modifier = Modifier.padding(4.dp).size(18.dp),
                    )
                }
            } else {
                OutlinedButton(
                    shape = RoundedCornerShape(999.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                    onClick = onAllow,
                ) { Text("Allow", fontSize = 11.5.sp) }
            }
        }
    }
}
