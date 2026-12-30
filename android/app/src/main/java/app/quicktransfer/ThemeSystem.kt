package app.quicktransfer

import android.content.Context
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color

enum class ThemeMaterial(val id: String, val label: String, val hint: String) {
    SOLID("solid", "Solid", "Flat colors"),
    MICA("mica", "Mica", "Soft tint"),
    FROSTED("frosted", "Frosted", "Blurred glass"),
    LIVE_RAYS("rays", "Live Rays", "Animated rays");

    companion object {
        fun fromId(id: String?): ThemeMaterial =
            entries.firstOrNull { it.id == id } ?: SOLID
    }
}

data class PaletteTokens(
    val windowBg: Color,
    val contentBg: Color,
    val sidebarBg: Color,
    val accent: Color,
    val accentInk: Color,
    val text: Color,
    val muted: Color,
    val border: Color,
    val nebulaA: Color,
    val nebulaB: Color,
)

data class AppPalette(
    val id: String,
    val name: String,
    val dark: PaletteTokens,
    val light: PaletteTokens,
)

object QuickTransferThemes {
    private const val PREFS_NAME = "quicktransfer_prefs"
    private const val KEY_DARK = "theme_dark"
    private const val KEY_MATERIAL = "theme_material"
    private const val KEY_PALETTE = "theme_palette"
    private const val KEY_PARTICLES = "theme_particle_count"
    private const val KEY_ONBOARDING_DONE = "onboarding_done"

    val palettes: List<AppPalette> = listOf(
        AppPalette(
            id = "midnight",
            name = "Midnight",
            dark = PaletteTokens(
                windowBg = Color(0xFF0B1120),
                contentBg = Color(0xFF131C31),
                sidebarBg = Color(0xFF0E1629),
                accent = Color(0xFF4CC3FF),
                accentInk = Color(0xFF0B1120),
                text = Color(0xFFF1F5FF),
                muted = Color(0xFF8CA1C7),
                border = Color(0xFF283654),
                nebulaA = Color(0xFF1E3A6E),
                nebulaB = Color(0xFF0F2847),
            ),
            light = PaletteTokens(
                windowBg = Color(0xFFEEF2F8),
                contentBg = Color(0xFFFFFFFF),
                sidebarBg = Color(0xFFE5EBF4),
                accent = Color(0xFF0066CC),
                accentInk = Color.White,
                text = Color(0xFF0F172A),
                muted = Color(0xFF536580),
                border = Color(0xFFCBD5E1),
                nebulaA = Color(0xFFBFD9FF),
                nebulaB = Color(0xFFDBEAFE),
            ),
        ),
        AppPalette(
            id = "obsidian",
            name = "Obsidian",
            dark = PaletteTokens(
                windowBg = Color(0xFF0A0A0D),
                contentBg = Color(0xFF16161B),
                sidebarBg = Color(0xFF111115),
                accent = Color(0xFFFF4D3D),
                accentInk = Color.White,
                text = Color(0xFFFAFAFA),
                muted = Color(0xFF9A9AA6),
                border = Color(0xFF2B2B34),
                nebulaA = Color(0xFF521A16),
                nebulaB = Color(0xFF2B1014),
            ),
            light = PaletteTokens(
                windowBg = Color(0xFFF4F4F6),
                contentBg = Color(0xFFFFFFFF),
                sidebarBg = Color(0xFFEDEDF1),
                accent = Color(0xFFE03C2D),
                accentInk = Color.White,
                text = Color(0xFF18181B),
                muted = Color(0xFF666672),
                border = Color(0xFFD8D8E0),
                nebulaA = Color(0xFFFFD4CF),
                nebulaB = Color(0xFFFFE8E0),
            ),
        ),
        AppPalette(
            id = "nord",
            name = "Nord",
            dark = PaletteTokens(
                windowBg = Color(0xFF242933),
                contentBg = Color(0xFF2E3440),
                sidebarBg = Color(0xFF272D38),
                accent = Color(0xFF88C0D0),
                accentInk = Color(0xFF0B1120),
                text = Color(0xFFECEFF4),
                muted = Color(0xFF98A6BD),
                border = Color(0xFF434C5E),
                nebulaA = Color(0xFF385270),
                nebulaB = Color(0xFF2C4157),
            ),
            light = PaletteTokens(
                windowBg = Color(0xFFECEFF4),
                contentBg = Color(0xFFF8F9FB),
                sidebarBg = Color(0xFFE5E9F0),
                accent = Color(0xFF4C709C),
                accentInk = Color.White,
                text = Color(0xFF2E3440),
                muted = Color(0xFF5C667A),
                border = Color(0xFFCBD2DE),
                nebulaA = Color(0xFFCBD8E8),
                nebulaB = Color(0xFFDDE6F0),
            ),
        ),
        AppPalette(
            id = "solarized",
            name = "Solarized",
            dark = PaletteTokens(
                windowBg = Color(0xFF00212B),
                contentBg = Color(0xFF073642),
                sidebarBg = Color(0xFF002833),
                accent = Color(0xFF2AA198),
                accentInk = Color.White,
                text = Color(0xFFEEE8D5),
                muted = Color(0xFF8DA1A3),
                border = Color(0xFF19505E),
                nebulaA = Color(0xFF0C5261),
                nebulaB = Color(0xFF063742),
            ),
            light = PaletteTokens(
                windowBg = Color(0xFFF5EFDC),
                contentBg = Color(0xFFFDF6E3),
                sidebarBg = Color(0xFFEEE8D5),
                accent = Color(0xFF1A857E),
                accentInk = Color.White,
                text = Color(0xFF073642),
                muted = Color(0xFF586E75),
                border = Color(0xFFD6CFB7),
                nebulaA = Color(0xFFCCE3DF),
                nebulaB = Color(0xFFE7E2CC),
            ),
        ),
        AppPalette(
            id = "catppuccin",
            name = "Catppuccin",
            dark = PaletteTokens(
                windowBg = Color(0xFF14141F),
                contentBg = Color(0xFF1E1E2E),
                sidebarBg = Color(0xFF181825),
                accent = Color(0xFFCBA6F7),
                accentInk = Color(0xFF14141F),
                text = Color(0xFFCDD6F4),
                muted = Color(0xFF9399B2),
                border = Color(0xFF45475A),
                nebulaA = Color(0xFF3B2B59),
                nebulaB = Color(0xFF1F2B4D),
            ),
            light = PaletteTokens(
                windowBg = Color(0xFFE6E9EF),
                contentBg = Color(0xFFEFF1F5),
                sidebarBg = Color(0xFFDCE0E8),
                accent = Color(0xFF8839EF),
                accentInk = Color.White,
                text = Color(0xFF4C4F69),
                muted = Color(0xFF6C6F85),
                border = Color(0xFFCCD0DA),
                nebulaA = Color(0xFFDBCBF7),
                nebulaB = Color(0xFFCADBFB),
            ),
        ),
        AppPalette(
            id = "emerald",
            name = "Emerald",
            dark = PaletteTokens(
                windowBg = Color(0xFF081713),
                contentBg = Color(0xFF0F241F),
                sidebarBg = Color(0xFF0B1C18),
                accent = Color(0xFF34D399),
                accentInk = Color(0xFF062C22),
                text = Color(0xFFECFDF5),
                muted = Color(0xFF8FB3A5),
                border = Color(0xFF20453B),
                nebulaA = Color(0xFF124A3A),
                nebulaB = Color(0xFF0D3138),
            ),
            light = PaletteTokens(
                windowBg = Color(0xFFEDF7F3),
                contentBg = Color(0xFFFFFFFF),
                sidebarBg = Color(0xFFE3F1EB),
                accent = Color(0xFF059669),
                accentInk = Color.White,
                text = Color(0xFF062C22),
                muted = Color(0xFF4D6F64),
                border = Color(0xFFC3DED4),
                nebulaA = Color(0xFFB7EBD8),
                nebulaB = Color(0xFFD1FAE5),
            ),
        ),
    )

    fun resolve(paletteId: String, isDark: Boolean): PaletteTokens {
        val found = palettes.firstOrNull { it.id == paletteId } ?: palettes.first()
        return if (isDark) found.dark else found.light
    }

    fun surfaceColor(tokens: PaletteTokens, material: ThemeMaterial, isDark: Boolean): Color =
        when (material) {
            ThemeMaterial.SOLID -> tokens.contentBg
            ThemeMaterial.MICA -> tokens.contentBg.copy(alpha = if (isDark) 0.88f else 0.92f)
            ThemeMaterial.FROSTED -> tokens.contentBg.copy(alpha = if (isDark) 0.62f else 0.72f)
            ThemeMaterial.LIVE_RAYS -> tokens.contentBg.copy(alpha = if (isDark) 0.56f else 0.68f)
        }

    fun navColor(tokens: PaletteTokens, material: ThemeMaterial, isDark: Boolean): Color =
        when (material) {
            ThemeMaterial.SOLID -> tokens.sidebarBg
            ThemeMaterial.MICA -> tokens.sidebarBg.copy(alpha = if (isDark) 0.92f else 0.94f)
            ThemeMaterial.FROSTED -> tokens.sidebarBg.copy(alpha = if (isDark) 0.72f else 0.78f)
            ThemeMaterial.LIVE_RAYS -> tokens.sidebarBg.copy(alpha = if (isDark) 0.66f else 0.76f)
        }

    fun borderColor(tokens: PaletteTokens, material: ThemeMaterial, isDark: Boolean): Color =
        when (material) {
            ThemeMaterial.SOLID -> tokens.border
            ThemeMaterial.MICA -> tokens.border.copy(alpha = 0.72f)
            ThemeMaterial.FROSTED, ThemeMaterial.LIVE_RAYS ->
                if (isDark) Color.White.copy(alpha = 0.16f) else Color(0xFF0F172A).copy(alpha = 0.12f)
        }

    fun backgroundBrush(tokens: PaletteTokens, material: ThemeMaterial): Brush =
        when (material) {
            ThemeMaterial.SOLID -> Brush.verticalGradient(listOf(tokens.windowBg, tokens.windowBg))
            ThemeMaterial.MICA -> Brush.verticalGradient(
                listOf(
                    tokens.nebulaA.copy(alpha = 0.42f),
                    tokens.windowBg,
                    tokens.nebulaB.copy(alpha = 0.35f),
                ),
            )
            ThemeMaterial.FROSTED, ThemeMaterial.LIVE_RAYS -> Brush.linearGradient(
                listOf(
                    tokens.nebulaA,
                    tokens.windowBg,
                    tokens.nebulaB,
                    tokens.accent.copy(alpha = 0.22f),
                ),
            )
        }

    data class SavedTheme(
        val isDark: Boolean,
        val material: ThemeMaterial,
        val paletteId: String,
        val particleCount: Int = 6000,
    )

    fun load(context: Context): SavedTheme {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val isDark = prefs.getBoolean(KEY_DARK, true)
        val material = ThemeMaterial.fromId(prefs.getString(KEY_MATERIAL, ThemeMaterial.SOLID.id))
        val paletteId = prefs.getString(KEY_PALETTE, "midnight") ?: "midnight"
        val particleCount = prefs.getInt(KEY_PARTICLES, 6000)
        return SavedTheme(isDark, material, paletteId, particleCount)
    }

    fun save(
        context: Context,
        isDark: Boolean,
        material: ThemeMaterial,
        paletteId: String,
        particleCount: Int = 6000,
    ) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_DARK, isDark)
            .putString(KEY_MATERIAL, material.id)
            .putString(KEY_PALETTE, paletteId)
            .putInt(KEY_PARTICLES, particleCount)
            .apply()
    }

    fun isOnboardingDone(context: Context): Boolean =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_ONBOARDING_DONE, false)

    fun setOnboardingDone(context: Context, done: Boolean) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_ONBOARDING_DONE, done)
            .apply()
    }
}
