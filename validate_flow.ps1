# teste_fluxo_xh.ps1 — validacao factual do fluxo de auth + CRUD (xh + servidor local)
# Pre: Postgres up + `cargo run` em 127.0.0.1:3000 + xh instalado
$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$base = "http://127.0.0.1:3000"

if (-not (Get-Command xh -ErrorAction SilentlyContinue)) {
    Write-Host "xh nao instalado (choco install xh ou winget)" -ForegroundColor Red
    exit 1
}

$user = "xh_$(Get-Random -Maximum 999999)"
$pass = "senha123"
$script:total = 0
$script:passes = 0

function Step($nome) { Write-Host "`n=== $nome ===" -ForegroundColor Cyan }

function Check($cond, $nome) {
    $script:total++
    if ($cond) { $script:passes++; Write-Host "  PASS: $nome" -ForegroundColor Green }
    else { Write-Host "  FAIL: $nome" -ForegroundColor Red; exit 1 }
}

function Call-Xh([string[]]$xhArgs) {
    # -v: imprime request e response; o warning do stderr (4xx/5xx) intercala de forma
    # nao-deterministica com o stdout, entao o parse e por LINHA: ancora no "HTTP/... 3xx"
    # e pega headers ate a 1a linha em branco e todo o resto como body.
    $oldEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $out = (& xh --ignore-stdin -v @xhArgs 2>&1) -join "`n"
    } finally {
        $ErrorActionPreference = $oldEap
    }

    $lines = $out -split "`r?`n"
    $code = $null
    $respIdx = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match "^HTTP/[\d.]+ (\d{3})") {
            $respIdx = $i
            $code = [int]$Matches[1]
        }
    }

    $headers = ""
    $body = ""
    if ($respIdx -ge 0) {
        $bodyStart = -1
        for ($i = $respIdx; $i -lt $lines.Count; $i++) {
            if ($lines[$i].Trim() -eq "") {
                $bodyStart = $i + 1
                break
            }
        }
        if ($bodyStart -lt 0) {
            $headers = ($lines[$respIdx..($lines.Count - 1)] -join "`n")
        } else {
            $headers = ($lines[$respIdx..($bodyStart - 1)] -join "`n")
            if ($bodyStart -lt $lines.Count) {
                $body = ($lines[$bodyStart..($lines.Count - 1)] -join "`n")
            }
        }
    }

    [pscustomobject]@{ Code = $code; Headers = $headers; Body = $body; Raw = $out }
}

Step "1. Servidor no ar"
$r = Call-Xh @("GET", "$base/login")
Check ($r.Code -eq 200) "GET /login -> 200 (servidor no ar)"

Step "2. /assets sem cookie -> 401"
$r = Call-Xh @("GET", "$base/assets")
Check ($r.Code -eq 401) "GET /assets sem cookie -> 401"

Step "3. Register -> 201 + cookie + corpo sem vazamento"
$r = Call-Xh @("--json", "POST", "$base/auth/register", "username=$user", "password=$pass")
Check ($r.Code -eq 201) "register -> 201"
$token = if ($r.Headers -match "token=([^;]+)") { $Matches[1] } else { $null }
Check ([bool]$token) "Set-Cookie com token"
Check ($r.Headers -match "HttpOnly") "cookie HttpOnly"
Check ($r.Headers -match "SameSite=Lax") "cookie SameSite=Lax"
Check ($r.Body -match "`"username`":\s*`"$user`"") "body com username"
Check ($r.Body -notmatch "password") "body SEM password/hash (fail-closed)"

Step "4. GET / com cookie -> 200 (dashboard)"
$r = Call-Xh @("GET", "$base/", "Cookie: token=$token")
Check ($r.Code -eq 200 -and $r.Body -match "Compre um abaixo") "GET / com cookie -> 200 dashboard (carteira vazia)"

Step "5. Register duplicado -> 409"
$r = Call-Xh @("--json", "POST", "$base/auth/register", "username=$user", "password=outra")
Check ($r.Code -eq 409 -and $r.Body -match "Usu[áa]rio j[áa] existe") "duplicado -> 409"

Step "6. GET /assets com cookie -> 200 (vazio)"
$r = Call-Xh @("GET", "$base/assets", "Cookie: token=$token")
Check ($r.Code -eq 200) "GET /assets com cookie -> 200"

Step "7. POST /assets -> 201 + BigDecimal como string"
$r = Call-Xh @("--json", "POST", "$base/assets", "name=Bitcoin", "value:=10", "Cookie: token=$token")
Check ($r.Code -eq 201) "create -> 201"
Check ($r.Body -match "`"value`":\s*`"10`"") "value serializa como string `"10`""
$id = if ($r.Body -match "`"asset_id`":\s*(\d+)") { $Matches[1] } else { "1" }

Step "8. GET /assets/{id} -> 200"
$r = Call-Xh @("GET", "$base/assets/$id", "Cookie: token=$token")
Check ($r.Code -eq 200 -and $r.Body -match "Bitcoin") "find -> 200 + nome"

Step "9. PUT /assets/{id} -> 200 atualizado"
$r = Call-Xh @("--json", "PUT", "$base/assets/$id", "name=Bitcoin Cash", "value:=20", "Cookie: token=$token")
Check ($r.Code -eq 200 -and $r.Body -match "`"value`":\s*`"20`"") "update -> 200 + valor novo"

Step "10. Token adulterado -> 401 em leitura e escrita"
$bad = $token.Substring(0, $token.Length - 3) + "abc"
$r = Call-Xh @("GET", "$base/assets", "Cookie: token=$bad")
Check ($r.Code -eq 401 -and $r.Body -match "Credenciais inv[áa]lidas") "token adulterado -> 401 (GET)"
$r = Call-Xh @("--json", "POST", "$base/assets", "name=X", "value:=1", "Cookie: token=$bad")
Check ($r.Code -eq 401) "token adulterado -> 401 (POST)"

Step "11. /hello_world publico -> 200"
$r = Call-Xh @("GET", "$base/hello_world")
Check ($r.Code -eq 200 -and $r.Body -match "Hello, World!") "GET /hello_world (sem cookie) -> 200 Hello, World!"

Step "12. compra via form -> 303"
$r = Call-Xh @("--form", "POST", "$base/portfolio/buy", "asset_id=$id", "quantity=2", "Cookie: token=$token")
Check ($r.Code -eq 303) "POST /portfolio/buy (form) -> 303 redirect /"

Step "13. GET / apos compra -> 200 + ativo na carteira"
$r = Call-Xh @("GET", "$base/", "Cookie: token=$token")
Check ($r.Code -eq 200 -and $r.Body -match "Bitcoin") "GET / com cookie -> 200 + Bitcoin na carteira"

Step "14. vende via form -> 303"
$r = Call-Xh @("--form", "POST", "$base/carteira/$id", "Cookie: token=$token")
Check ($r.Code -eq 303) "POST /carteira/{id} (vender) -> 303 redirect /"

Step "15. GET / apos venda -> carteira vazia"
$r = Call-Xh @("GET", "$base/", "Cookie: token=$token")
Check ($r.Code -eq 200 -and $r.Body -match "Compre um abaixo") "GET / apos venda -> carteira vazia"

Step "16. compra sem cookie -> 401"
$r = Call-Xh @("--form", "POST", "$base/portfolio/buy", "asset_id=$id", "quantity=2")
Check ($r.Code -eq 401 -and $r.Body -match "ausente") "POST /portfolio/buy sem cookie -> 401"

Step "11. Login ok -> 200; senha errada -> 401; inexistente -> 404"
$r = Call-Xh @("--json", "POST", "$base/auth/login", "username=$user", "password=$pass")
Check ($r.Code -eq 200 -and $r.Headers -match "token=") "login ok -> 200 + cookie"
Check ($r.Body -notmatch "password") "login sem vazamento"
$r = Call-Xh @("--json", "POST", "$base/auth/login", "username=$user", "password=errada")
Check ($r.Code -eq 401) "senha errada -> 401"
$r = Call-Xh @("--json", "POST", "$base/auth/login", "username=xh_inexistente", "password=$pass")
Check ($r.Code -eq 404 -and $r.Body -match "Usu[áa]rio n[ãa]o encontrado") "inexistente -> 404"

Step "12. DELETE -> 204 + GET pos-delete -> 404"
$r = Call-Xh @("DELETE", "$base/assets/$id", "Cookie: token=$token")
Check ($r.Code -eq 204) "delete -> 204"
$r = Call-Xh @("GET", "$base/assets/$id", "Cookie: token=$token")
Check ($r.Code -eq 404) "find pos-delete -> 404"

Step "13. Logout -> 204 + cookie removido"
$r = Call-Xh @("POST", "$base/auth/logout", "Cookie: token=$token")
Check ($r.Code -eq 204 -and $r.Headers -match "token=") "logout -> 204 + Set-Cookie de remocao"
$r = Call-Xh @("GET", "$base/assets")
Check ($r.Code -eq 401) "sem cookie apos logout -> 401"

Step "14. Fato JWT stateless: token antigo ainda vale (ate expirar)"
$r = Call-Xh @("GET", "$base/assets", "Cookie: token=$token")
Check ($r.Code -eq 200) "token pos-logout ainda valido -> 200 (esperado, stateless)"

Step "15. Smoke checks de paginas (frontend)"
$r = Call-Xh @("GET", "$base/login")
Check ($r.Code -eq 200 -and $r.Body -match "<form") "GET /login -> 200 + form"

$r = Call-Xh @("GET", "$base/register")
Check ($r.Code -eq 200 -and $r.Body -match "<form") "GET /register -> 200 + form"

$r = Call-Xh @("GET", "$base/")
Check ($r.Code -eq 303 -and $r.Headers -match "location: /login") "GET / sem cookie -> 303 + location /login"

Write-Host "`nRESULTADO: $($script:passes)/$($script:total) PASS" -ForegroundColor Green
