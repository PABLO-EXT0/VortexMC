package space.vortexmc.android;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.util.Arrays;
import javax.crypto.KeyGenerator;
import javax.crypto.Mac;
import javax.crypto.SecretKey;

/** Authenticated public profile only. No Microsoft or game credentials are stored. */
final class OwnerRecord {
    private static final String ALIAS = "vortex.debug.owner.v1";
    interface Keys { SecretKey get(boolean create) throws Exception; }
    private final Keys keys;
    private final AtomicFile file;

    OwnerRecord(File directory, Keys keys) {
        this.keys = keys;
        file = new AtomicFile(new File(directory, ALIAS));
    }

    static SecretKey deviceKey(boolean create) throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        SecretKey existing = (SecretKey) store.getKey(ALIAS, null);
        if (existing != null || !create) return existing;
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_HMAC_SHA256, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(ALIAS,
                KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY).build());
        return generator.generateKey();
    }

    private byte[] tag(byte[] data, boolean create) throws Exception {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(keys.get(create));
        return mac.doFinal(data);
    }

    void save(String uuid, String name) throws Exception {
        byte[] data = (uuid + "/" + name).getBytes(StandardCharsets.US_ASCII);
        byte[] signature = tag(data, true);
        FileOutputStream out = file.startWrite();
        try {
            out.write(signature);
            out.write(data);
            file.finishWrite(out);
        } catch (Exception failure) {
            file.failWrite(out);
            throw failure;
        }
    }

    String[] read() {
        try {
            if (!file.getBaseFile().isFile() || file.getBaseFile().length() > 81) return null;
            byte[] raw = file.readFully();
            if (raw.length < 66 || raw.length > 81) return null;
            byte[] data = Arrays.copyOfRange(raw, 32, raw.length);
            if (!MessageDigest.isEqual(Arrays.copyOf(raw, 32), tag(data, false))) return null;
            String profile = new String(data, StandardCharsets.US_ASCII);
            return profile.matches("[0-9a-f]{32}/[a-zA-Z0-9_]{1,16}") ? profile.split("/") : null;
        } catch (Exception missingOrInvalid) { return null; }
    }

    void delete() {
        file.delete();
        if (file.getBaseFile().exists()) throw new IllegalStateException("Could not remove offline profile");
    }
}
