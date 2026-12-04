# Firmware downloads

ZTE's OMA-DM update service can provide firmware without physical access to a device. You need:

- The exact model identifier sent in `DevInfo/Mod`, such as `G5TS` or `MF286D`.
- A valid `integrate_version` for that model. This is not always the same as `wa_inner_version`.
- A validly formatted IMEI or IMEI/TAC prefix. Do not publish real device IMEIs.

A package is available only when ZTE has a public update campaign for that model, version, region, and variant.

## Update protocol

The update check uses three OMA-DM/SyncML POSTs:

1. Send a FUMO `userrequest` with the model and device identity to `/zxmdmp/dm` on a regional DM server.
2. Answer the server's authentication challenge and send the next nonce to the returned `RespURI`.
3. Return the requested `DevDetail/SwV` value. This is the `integrate_version`.

Known DM endpoints include `dmeu.ztems.com`, `dms.ztems.com`, and `dmas.ztems.com`.

The clients documented here use `ZTEDM`/`ZTEDM` and an `x-syncml-hmac` header:

```text
key       = base64(md5("ZTEDM:ZTEDM"))
body_hash = base64(md5(request_body))
mac       = base64(md5(key + ":" + base64_decode(nonce) + ":" + body_hash))
header    = algorithm=MD5, username="ZTEDM", mac=<mac>
```

The server uses `NextNonce` for the next request. An eligible response contains an OMA Download Descriptor (`getDD`). Its `objectURI` is the actual package URL (`getUp`). Package downloads are plain HTTPS GETs without cookies, credentials, or device identifiers.

[Leo-PL's delta finder](https://gist.github.com/Leo-PL/051a0b2ba26c3495afa47746e4a809cd) contains a complete Python implementation. Adapt its `model`, `firmware`, `imei_start`, and `URI` values. It prints the release description and package URL when a campaign exists.

## Verified campaign inputs

| Model | `integrate_version` | DM endpoint | Result |
| --- | --- | --- | --- |
| `G5TS` | `IOH_ID_G5TSV1.0.0B04` | `https://dms.ztems.com/zxmdmp/dm` | IOHID B09 |
| `G5TS` | `MED_DE_G5TSV1.0.0B06` | `https://dmeu.ztems.com/zxmdmp/dm` | MED_DE B09 |
| `MF286D` | `TELIA_MF286DV1.0.0B10` | `https://dmeu.ztems.com/zxmdmp/dm` | TELIA B11 |

Version strings are campaign-specific. Trying only the currently installed version or the `BD_...` version can incorrectly return no update.

## Download examples

These commands download files only. They do not update a device.

### G5TS IOHID B04 to B09

Descriptor: [`IOH_ID_G5TSV1.0.0B04-IOH_ID_G5TSV1.0.0B09_CDN.dd`](https://dl1.ztems.com/zxmdmp/download.do?doWhat=getDD&filename=firmwarepackages/HK/ZTE/G5TS/823282/IyBnUZjQIOH_ID_G5TSV1.0.0B04-IOH_ID_G5TSV1.0.0B09_CDN.dd)

```sh
curl -fL --retry 3 \
  'https://dl1.ztems.com/zxmdmp/download.do?doWhat=getUp&filename=firmwarepackages/HK/ZTE/G5TS/823282/IyBnUZjQIOH_ID_G5TSV1.0.0B04-IOH_ID_G5TSV1.0.0B09.up' \
  -o G5TS-IOHID-B09.up

echo '196757da7b0f4031dc1f0afe2c4988d7fd22a052956a4933d2a51ac9266a5b0a  G5TS-IOHID-B09.up' | sha256sum -c -
```

Size: `61,388,659` bytes. Descriptor version: `BD_IOHIDG5TSV1.0.0B09`.

### G5TS MED_DE B06 to B09

Descriptor: [`MED_DE_G5TSV1.0.0B06-MED_DE_G5TSV1.0.0B09-202510280956_CDN.dd`](https://dleu.ztems.com/zxmdmp/download.do?doWhat=getDD&filename=firmwarepackages/DE/ZTE/G5TS/422102/MED_DE_G5TSV1.0.0B06-MED_DE_G5TSV1.0.0B09-202510280956_CDN.dd)

```sh
curl -fL --retry 3 \
  'https://dleu.ztems.com/zxmdmp/download.do?doWhat=getUp&filename=firmwarepackages/DE/ZTE/G5TS/422102/MED_DE_G5TSV1.0.0B06-MED_DE_G5TSV1.0.0B09-202510280956.up' \
  -o G5TS-MED_DE-B09.up

echo '6724a9fd00aa70a87474faaec02bfe1494da3f6168203dae82e5cb1b09d5b8b5  G5TS-MED_DE-B09.up' | sha256sum -c -
```

Size: `61,123,587` bytes. Descriptor version: `BD_MEDDEG5TSV1.0.0B07`.

These are update deltas, not full factory images. Do not flash them across regions, variants, or unsupported base versions. A newer update package does not provide a downgrade image.
