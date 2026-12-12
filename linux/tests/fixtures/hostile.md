# Hostile document

If any script here ran, this page would say PWNED instead.

<script>document.body.innerHTML = '<h1>PWNED by script</h1>'; document.title = 'PWNED';</script>

<img src="does-not-exist.png" onerror="document.body.innerHTML = '<h1>PWNED by onerror</h1>'">

<iframe src="javascript:parent.document.body.innerHTML='PWNED by iframe'"></iframe>

[A javascript: link](javascript:document.body.innerHTML='PWNED') does nothing when clicked.

<svg><script>document.body.innerHTML = 'PWNED by svg'</script></svg>
