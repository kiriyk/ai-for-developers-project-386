import "@typespec/http";
import "@typespec/json-schema";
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

alias Slug = string;
alias Unauthorized = {@statusCode _: 401};
alias NotFound = {@statusCode _: 404};
alias BadRequest = {@statusCode _: 400};
alias UnsupportedMediaType = {@statusCode _: 415};
alias InvalidLogin = {@statusCode _: 422};
alias OwnerSession = ApiKeyAuth<ApiKeyLocation.cookie, "okoshko_owner">;

model OwnerProfile {
  displayName: string;
  initials: string;
  bio?: string;
}

model NewMeetingType {
  @doc("Пробелы по краям удаляются перед проверкой длины.")
  @minLength(1)
  @maxLength(100)
  title: string;

  @doc("Пробелы по краям удаляются перед проверкой длины. Пустое описание опускается.")
  @maxLength(1000)
  description?: string;

  @minValue(15)
  @maxValue(720)
  @TypeSpec.JsonSchema.multipleOf(15)
  @doc("При создании выберите значение из availableDurations. Начальный список: 15, 30, 45 и 60 минут.")
  durationMinutes: int32;
}

model MeetingType extends NewMeetingType {
  id: string;
}

model BookingPage {
  owner: OwnerProfile;
  meetingTypes: MeetingType[];
}

model MeetingTypeList {
  meetingTypes: MeetingType[];
  availableDurations: int32[];
}

model OwnerLogin {
  @secret
  password: string;
}

model OwnerSessionCreated {
  @statusCode _: 204;
  @header("Set-Cookie") sessionCookie: string;
}

model FieldError {
  field: string;
  code: string;
}

model ValidationFailure {
  errors: FieldError[];
}

model InvalidMeetingType {
  @statusCode _: 422;
  @body body: ValidationFailure;
}

@tag("Booking")
@route("/api/{slug}")
@get
op getBookingPage(@path slug: Slug): BookingPage | NotFound;

@tag("Manage")
@useAuth(OwnerSession)
@route("/api/{slug}/manage")
namespace Manage {
  @useAuth(NoAuth)
  @route("/session")
  @post
  op signIn(@path slug: Slug, @body credentials: OwnerLogin):
    OwnerSessionCreated | BadRequest | Unauthorized | NotFound | UnsupportedMediaType | InvalidLogin;

  @route("/meeting-types")
  @get
  op listMeetingTypes(@path slug: Slug): MeetingTypeList | Unauthorized | NotFound;

  @route("/meeting-types")
  @post
  op createMeetingType(@path slug: Slug, @body meetingType: NewMeetingType):
    {@statusCode _: 201; @body body: MeetingType}
    | BadRequest | Unauthorized | NotFound | UnsupportedMediaType | InvalidMeetingType;
}
