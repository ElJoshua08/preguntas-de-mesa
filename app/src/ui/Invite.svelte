<script lang="ts">
  import QRCode from 'qrcode'

  let { link, code }: { link: string; code: string } = $props()

  const qr = $derived.by(() => {
    const { modules } = QRCode.create(link, { errorCorrectionLevel: 'M' })
    let path = ''
    for (let y = 0; y < modules.size; y++)
      for (let x = 0; x < modules.size; x++) if (modules.get(y, x)) path += `M${x} ${y}h1v1h-1z`
    return { size: modules.size, path }
  })
</script>

<div class="invite">
  <svg viewBox="-3 -3 {qr.size + 6} {qr.size + 6}" role="img" aria-label="Código QR para entrar en la sala {code}">
    <path d={qr.path} />
  </svg>
  <p>Escanéalo con la cámara o entra en</p>
  <p class="link">{link.replace(/^https?:\/\//, '')}</p>
</div>

<style>
  .invite {
    display: grid;
    justify-items: center;
    text-align: center;
    gap: 2px;
    color: var(--soft);
  }
  /* A QR has to stay dark on white, whatever the theme. */
  svg {
    width: min(62vw, 230px);
    margin-bottom: 8px;
    border-radius: 24px;
    background: #fff;
    shape-rendering: crispEdges;
  }
  path {
    fill: #000;
    stroke: none;
  }
  .link {
    color: var(--ink);
    font-weight: 650;
    overflow-wrap: anywhere;
    -webkit-user-select: text;
    user-select: text;
  }
</style>
