// ============================================================================
// NintypeSettings.kt - Ustawienia modułu Nintype dla FlorisBoard
// ============================================================================
//
// Ten plik zawiera:
// 1. NintypePreferences - wrapper dla SharedPreferences
// 2. NintypeSettingsFragment - ekran ustawień (PreferenceScreen)
// 3. NativeSettings - JNI binding do przekazania ustawień do Rust
//
// ============================================================================

package org.florisboard.libnative

import android.content.Context
import android.content.SharedPreferences
import android.os.Bundle
import android.util.Log
import androidx.preference.*

/**
 * Klucze preferencji dla modułu Nintype.
 */
object NintypePrefsKeys {
    const val PREFS_NAME = "nintype_settings"
    
    // Główne przełączniki
    const val KEY_ENABLED = "nintype_enabled"
    const val KEY_DEBUG_VISUALS = "debug_visuals"
    
    // Czułość i precyzja
    const val KEY_SENSITIVITY = "swipe_sensitivity"
    const val KEY_KALMAN_SMOOTHING = "kalman_smoothing"
    const val KEY_MIN_SWIPE_LENGTH = "min_swipe_length"
    
    // Wizualne
    const val KEY_TRAIL_ENABLED = "trail_enabled"
    const val KEY_TRAIL_COLOR = "trail_color"
    const val KEY_PARTICLES_ENABLED = "particles_enabled"
    const val KEY_GLOW_ENABLED = "glow_enabled"
    
    // Dual-finger
    const val KEY_DUAL_SWIPE_ENABLED = "dual_swipe_enabled"
    
    // Słownik
    const val KEY_DICTIONARY_LANGUAGE = "dictionary_language"
    const val KEY_FREQUENCY_WEIGHT = "frequency_weight"
}

/**
 * Wrapper dla SharedPreferences z typowanymi metodami.
 *
 * ## Użycie:
 *
 * ```kotlin
 * val prefs = NintypePreferences(context)
 *
 * // Odczyt
 * if (prefs.isEnabled) {
 *     val sensitivity = prefs.sensitivity
 * }
 *
 * // Zapis
 * prefs.sensitivity = 0.8f
 * ```
 */
class NintypePreferences(context: Context) {

    private val prefs: SharedPreferences = context.getSharedPreferences(
        NintypePrefsKeys.PREFS_NAME,
        Context.MODE_PRIVATE
    )

    private val listeners = mutableListOf<OnSettingsChangedListener>()

    // ========================================================================
    // Main toggles
    // ========================================================================

    /** Czy tryb Nintype jest włączony */
    var isEnabled: Boolean
        get() = prefs.getBoolean(NintypePrefsKeys.KEY_ENABLED, false)
        set(value) = prefs.edit().putBoolean(NintypePrefsKeys.KEY_ENABLED, value).apply()
            .also { notifyListeners() }

    /** Czy pokazywać debug visuals */
    var debugVisuals: Boolean
        get() = prefs.getBoolean(NintypePrefsKeys.KEY_DEBUG_VISUALS, false)
        set(value) = prefs.edit().putBoolean(NintypePrefsKeys.KEY_DEBUG_VISUALS, value).apply()
            .also { notifyListeners() }

    // ========================================================================
    // Sensitivity & Precision
    // ========================================================================

    /** Czułość swipe (0.1 - 2.0, domyślnie 1.0) */
    var sensitivity: Float
        get() = prefs.getFloat(NintypePrefsKeys.KEY_SENSITIVITY, 1.0f)
        set(value) = prefs.edit().putFloat(NintypePrefsKeys.KEY_SENSITIVITY, value.coerceIn(0.1f, 2.0f)).apply()
            .also { notifyListeners() }

    /** Siła wygładzania Kalmana (0.0 - 1.0, domyślnie 0.5) */
    var kalmanSmoothing: Float
        get() = prefs.getFloat(NintypePrefsKeys.KEY_KALMAN_SMOOTHING, 0.5f)
        set(value) = prefs.edit().putFloat(NintypePrefsKeys.KEY_KALMAN_SMOOTHING, value.coerceIn(0f, 1f)).apply()
            .also { notifyListeners() }

    /** Minimalna długość swipe do rozpoznania (piksele) */
    var minSwipeLength: Int
        get() = prefs.getInt(NintypePrefsKeys.KEY_MIN_SWIPE_LENGTH, 50)
        set(value) = prefs.edit().putInt(NintypePrefsKeys.KEY_MIN_SWIPE_LENGTH, value.coerceIn(20, 200)).apply()
            .also { notifyListeners() }

    // ========================================================================
    // Visual effects
    // ========================================================================

    /** Czy rysować ślad gestu */
    var trailEnabled: Boolean
        get() = prefs.getBoolean(NintypePrefsKeys.KEY_TRAIL_ENABLED, true)
        set(value) = prefs.edit().putBoolean(NintypePrefsKeys.KEY_TRAIL_ENABLED, value).apply()
            .also { notifyListeners() }

    /** Kolor śladu (ARGB) */
    var trailColor: Int
        get() = prefs.getInt(NintypePrefsKeys.KEY_TRAIL_COLOR, 0xFFFF5722.toInt())
        set(value) = prefs.edit().putInt(NintypePrefsKeys.KEY_TRAIL_COLOR, value).apply()
            .also { notifyListeners() }

    /** Czy włączyć cząsteczki */
    var particlesEnabled: Boolean
        get() = prefs.getBoolean(NintypePrefsKeys.KEY_PARTICLES_ENABLED, true)
        set(value) = prefs.edit().putBoolean(NintypePrefsKeys.KEY_PARTICLES_ENABLED, value).apply()
            .also { notifyListeners() }

    /** Czy włączyć efekt glow */
    var glowEnabled: Boolean
        get() = prefs.getBoolean(NintypePrefsKeys.KEY_GLOW_ENABLED, true)
        set(value) = prefs.edit().putBoolean(NintypePrefsKeys.KEY_GLOW_ENABLED, value).apply()
            .also { notifyListeners() }

    // ========================================================================
    // Dual-finger
    // ========================================================================

    /** Czy włączyć dual-swipe (dwupalcowe pisanie) */
    var dualSwipeEnabled: Boolean
        get() = prefs.getBoolean(NintypePrefsKeys.KEY_DUAL_SWIPE_ENABLED, true)
        set(value) = prefs.edit().putBoolean(NintypePrefsKeys.KEY_DUAL_SWIPE_ENABLED, value).apply()
            .also { notifyListeners() }

    // ========================================================================
    // Dictionary
    // ========================================================================

    /** Język słownika */
    var dictionaryLanguage: String
        get() = prefs.getString(NintypePrefsKeys.KEY_DICTIONARY_LANGUAGE, "en") ?: "en"
        set(value) = prefs.edit().putString(NintypePrefsKeys.KEY_DICTIONARY_LANGUAGE, value).apply()
            .also { notifyListeners() }

    /** Waga frekwencji słów (0.0 - 1.0) */
    var frequencyWeight: Float
        get() = prefs.getFloat(NintypePrefsKeys.KEY_FREQUENCY_WEIGHT, 0.3f)
        set(value) = prefs.edit().putFloat(NintypePrefsKeys.KEY_FREQUENCY_WEIGHT, value.coerceIn(0f, 1f)).apply()
            .also { notifyListeners() }

    // ========================================================================
    // Listeners
    // ========================================================================

    interface OnSettingsChangedListener {
        fun onSettingsChanged()
    }

    fun addListener(listener: OnSettingsChangedListener) {
        listeners.add(listener)
    }

    fun removeListener(listener: OnSettingsChangedListener) {
        listeners.remove(listener)
    }

    private fun notifyListeners() {
        listeners.forEach { it.onSettingsChanged() }
    }

    // ========================================================================
    // Sync with Rust
    // ========================================================================

    /**
     * Przekazuje wszystkie ustawienia do Rust.
     *
     * Wywołaj przy starcie aplikacji i po zmianie ustawień.
     */
    fun syncToRust() {
        NativeSettings.setEnabled(isEnabled)
        NativeSettings.setDebugVisuals(debugVisuals)
        NativeSettings.setSensitivity(sensitivity)
        NativeSettings.setKalmanSmoothing(kalmanSmoothing)
        NativeSettings.setMinSwipeLength(minSwipeLength)
        NativeSettings.setDualSwipeEnabled(dualSwipeEnabled)
        NativeSettings.setFrequencyWeight(frequencyWeight)
        
        Log.i("NintypePreferences", "Settings synced to Rust: enabled=$isEnabled, sensitivity=$sensitivity")
    }

    /**
     * Eksportuje ustawienia jako Bundle (dla debug/backup).
     */
    fun toBundle(): Bundle {
        return Bundle().apply {
            putBoolean(NintypePrefsKeys.KEY_ENABLED, isEnabled)
            putBoolean(NintypePrefsKeys.KEY_DEBUG_VISUALS, debugVisuals)
            putFloat(NintypePrefsKeys.KEY_SENSITIVITY, sensitivity)
            putFloat(NintypePrefsKeys.KEY_KALMAN_SMOOTHING, kalmanSmoothing)
            putInt(NintypePrefsKeys.KEY_MIN_SWIPE_LENGTH, minSwipeLength)
            putBoolean(NintypePrefsKeys.KEY_TRAIL_ENABLED, trailEnabled)
            putBoolean(NintypePrefsKeys.KEY_PARTICLES_ENABLED, particlesEnabled)
            putBoolean(NintypePrefsKeys.KEY_GLOW_ENABLED, glowEnabled)
            putBoolean(NintypePrefsKeys.KEY_DUAL_SWIPE_ENABLED, dualSwipeEnabled)
        }
    }
}

// ============================================================================
// Settings Fragment (PreferenceScreen)
// ============================================================================

/**
 * Fragment ustawień dla modułu Nintype.
 *
 * ## Dodaj do activity:
 *
 * ```kotlin
 * supportFragmentManager.beginTransaction()
 *     .replace(R.id.settings_container, NintypeSettingsFragment())
 *     .commit()
 * ```
 *
 * ## Lub w XML preferencji (res/xml/nintype_preferences.xml):
 *
 * ```xml
 * <PreferenceScreen xmlns:app="http://schemas.android.com/apk/res-auto">
 *     <SwitchPreferenceCompat
 *         app:key="nintype_enabled"
 *         app:title="Enable Nintype Mode" />
 * </PreferenceScreen>
 * ```
 */
class NintypeSettingsFragment : PreferenceFragmentCompat() {

    private lateinit var prefs: NintypePreferences

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        prefs = NintypePreferences(requireContext())

        // Utwórz ekran preferencji programowo
        val screen = preferenceManager.createPreferenceScreen(requireContext())

        // ====================================================================
        // Główne przełączniki
        // ====================================================================
        val mainCategory = PreferenceCategory(requireContext()).apply {
            title = "Main"
            key = "category_main"
        }
        screen.addPreference(mainCategory)

        // Enable Nintype Mode
        mainCategory.addPreference(SwitchPreferenceCompat(requireContext()).apply {
            key = NintypePrefsKeys.KEY_ENABLED
            title = "Enable Nintype Mode"
            summary = "Use swipe-to-type with dual-finger support"
            setDefaultValue(false)
            setOnPreferenceChangeListener { _, newValue ->
                prefs.isEnabled = newValue as Boolean
                prefs.syncToRust()
                true
            }
        })

        // Debug Visuals
        mainCategory.addPreference(SwitchPreferenceCompat(requireContext()).apply {
            key = NintypePrefsKeys.KEY_DEBUG_VISUALS
            title = "Debug Visuals"
            summary = "Show gesture points and timing info"
            setDefaultValue(false)
            setOnPreferenceChangeListener { _, newValue ->
                prefs.debugVisuals = newValue as Boolean
                prefs.syncToRust()
                true
            }
        })

        // ====================================================================
        // Sensitivity
        // ====================================================================
        val sensitivityCategory = PreferenceCategory(requireContext()).apply {
            title = "Sensitivity"
            key = "category_sensitivity"
        }
        screen.addPreference(sensitivityCategory)

        // Sensitivity slider
        sensitivityCategory.addPreference(SeekBarPreference(requireContext()).apply {
            key = NintypePrefsKeys.KEY_SENSITIVITY
            title = "Swipe Sensitivity"
            min = 1
            max = 20
            setDefaultValue(10)
            showSeekBarValue = true
            setOnPreferenceChangeListener { _, newValue ->
                prefs.sensitivity = (newValue as Int) / 10f
                prefs.syncToRust()
                true
            }
        })

        // Kalman smoothing
        sensitivityCategory.addPreference(SeekBarPreference(requireContext()).apply {
            key = NintypePrefsKeys.KEY_KALMAN_SMOOTHING
            title = "Path Smoothing"
            summary = "Kalman filter strength"
            min = 0
            max = 10
            setDefaultValue(5)
            showSeekBarValue = true
            setOnPreferenceChangeListener { _, newValue ->
                prefs.kalmanSmoothing = (newValue as Int) / 10f
                prefs.syncToRust()
                true
            }
        })

        // ====================================================================
        // Visual Effects
        // ====================================================================
        val visualCategory = PreferenceCategory(requireContext()).apply {
            title = "Visual Effects"
            key = "category_visual"
        }
        screen.addPreference(visualCategory)

        // Trail
        visualCategory.addPreference(SwitchPreferenceCompat(requireContext()).apply {
            key = NintypePrefsKeys.KEY_TRAIL_ENABLED
            title = "Gesture Trail"
            summary = "Show path while swiping"
            setDefaultValue(true)
        })

        // Particles
        visualCategory.addPreference(SwitchPreferenceCompat(requireContext()).apply {
            key = NintypePrefsKeys.KEY_PARTICLES_ENABLED
            title = "Particle Effects"
            summary = "Sparkle particles on gesture"
            setDefaultValue(true)
        })

        // Glow
        visualCategory.addPreference(SwitchPreferenceCompat(requireContext()).apply {
            key = NintypePrefsKeys.KEY_GLOW_ENABLED
            title = "Neon Glow"
            summary = "Glowing trail effect"
            setDefaultValue(true)
        })

        // ====================================================================
        // Advanced
        // ====================================================================
        val advancedCategory = PreferenceCategory(requireContext()).apply {
            title = "Advanced"
            key = "category_advanced"
        }
        screen.addPreference(advancedCategory)

        // Dual-swipe
        advancedCategory.addPreference(SwitchPreferenceCompat(requireContext()).apply {
            key = NintypePrefsKeys.KEY_DUAL_SWIPE_ENABLED
            title = "Dual-Finger Swipe"
            summary = "Type with both hands simultaneously"
            setDefaultValue(true)
            setOnPreferenceChangeListener { _, newValue ->
                prefs.dualSwipeEnabled = newValue as Boolean
                prefs.syncToRust()
                true
            }
        })

        // Word frequency weight
        advancedCategory.addPreference(SeekBarPreference(requireContext()).apply {
            key = NintypePrefsKeys.KEY_FREQUENCY_WEIGHT
            title = "Word Frequency Weight"
            summary = "How much to favor common words"
            min = 0
            max = 10
            setDefaultValue(3)
            showSeekBarValue = true
            setOnPreferenceChangeListener { _, newValue ->
                prefs.frequencyWeight = (newValue as Int) / 10f
                prefs.syncToRust()
                true
            }
        })

        preferenceScreen = screen
    }

    override fun onResume() {
        super.onResume()
        // Sync settings on resume
        prefs.syncToRust()
    }
}

// ============================================================================
// JNI Bindings
// ============================================================================

/**
 * Native bindings do przekazywania ustawień do Rust.
 */
object NativeSettings {

    init {
        System.loadLibrary("fl_native")
    }

    /** Włącza/wyłącza tryb Nintype */
    @JvmStatic
    external fun setEnabled(enabled: Boolean)

    /** Włącza/wyłącza debug visuals */
    @JvmStatic
    external fun setDebugVisuals(enabled: Boolean)

    /** Ustawia czułość (0.1 - 2.0) */
    @JvmStatic
    external fun setSensitivity(sensitivity: Float)

    /** Ustawia siłę wygładzania Kalmana (0.0 - 1.0) */
    @JvmStatic
    external fun setKalmanSmoothing(strength: Float)

    /** Ustawia minimalną długość swipe */
    @JvmStatic
    external fun setMinSwipeLength(pixels: Int)

    /** Włącza/wyłącza dual-swipe */
    @JvmStatic
    external fun setDualSwipeEnabled(enabled: Boolean)

    /** Ustawia wagę frekwencji słów */
    @JvmStatic
    external fun setFrequencyWeight(weight: Float)

    /** Pobiera wszystkie ustawienia jako JSON (debug) */
    @JvmStatic
    external fun getSettingsJson(): String
}
