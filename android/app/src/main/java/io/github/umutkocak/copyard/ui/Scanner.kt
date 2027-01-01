package io.github.umutkocak.copyard.ui

import android.util.Size
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.util.concurrent.Executors

/** What the camera sees. Reads QR codes on the phone itself; no picture is kept. */
@Composable
fun Scanner(onFound: (String) -> Unit) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val found by rememberUpdatedState(onFound)
    val view = remember { PreviewView(context).apply { implementationMode = PreviewView.ImplementationMode.COMPATIBLE } }
    DisposableEffect(owner) {
        val main = ContextCompat.getMainExecutor(context)
        val reading = Executors.newSingleThreadExecutor()
        val provider = ProcessCameraProvider.getInstance(context)
        provider.addListener({
            val preview = Preview.Builder().build().apply { surfaceProvider = view.surfaceProvider }
            val sizes = ResolutionSelector.Builder()
                .setResolutionStrategy(ResolutionStrategy(Size(1280, 720), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER))
                .build()
            val analysis = ImageAnalysis.Builder().setResolutionSelector(sizes).build()
            analysis.setAnalyzer(reading) { image ->
                image.use(::read)?.let { text -> main.execute { found(text) } }
            }
            runCatching {
                val cameras = provider.get()
                val camera = listOf(CameraSelector.DEFAULT_BACK_CAMERA, CameraSelector.DEFAULT_FRONT_CAMERA).firstOrNull(cameras::hasCamera)
                if (camera != null) cameras.bindToLifecycle(owner, camera, preview, analysis)
            }
        }, main)
        onDispose {
            runCatching { provider.get().unbindAll() }
            reading.shutdown()
        }
    }
    AndroidView({ view }, Modifier.fillMaxSize())
}

private val hints = mapOf(DecodeHintType.TRY_HARDER to true)

private fun read(image: ImageProxy): String? {
    val plane = image.planes[0]
    val bytes = ByteArray(plane.buffer.remaining()).also(plane.buffer::get)
    val light = PlanarYUVLuminanceSource(bytes, plane.rowStride, image.height, 0, 0, image.width, image.height, false)
    return runCatching { QRCodeReader().decode(BinaryBitmap(HybridBinarizer(light)), hints).text }.getOrNull()
}
