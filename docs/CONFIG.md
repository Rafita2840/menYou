# Config

The config lives in `%USERPROFILE%\.config\menyou\config.yaml`. Missing keys take their defaults, and an unknown key is an error that names it. The types are in `crates/menyou-core/src/config.rs`; a new key goes into those types, the settings app and this page in the same pull request.

```yaml
bar:
  position: bottom   # bottom | top
  height: 48         # px at 100% scaling
  alignment: center  # left | center
```

## `bar`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `position` | `bottom` \| `top` | `bottom` | Screen edge the bar sits on. At the top, the bar leaves room for nutch's island. |
| `height` | integer | `48` | Height in pixels at 100% scaling. |
| `alignment` | `left` \| `center` | `center` | Where the app icons line up. |
