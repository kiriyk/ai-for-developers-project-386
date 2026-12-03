import "@typespec/http";
import "@typespec/openapi3";

using TypeSpec.Http;

@service(#{ title: "Окошко API" })
@server("http://localhost:3000", "Локальная разработка")
namespace Okoshko;

model Health {
  status: "ok";
}

@tag("Health")
@route("/api/health")
@get
op checkHealth(): Health;
