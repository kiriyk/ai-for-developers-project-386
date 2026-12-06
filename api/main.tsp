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
alias TextError<Status extends int32> = {
  @statusCode status: Status;
  @header contentType: "text/plain";
  @body body: string;
};
alias BadRequest = TextError<400>;
alias UnsupportedMediaType = TextError<415>;
alias InvalidLogin = TextError<422>;
alias OwnerSession = ApiKeyAuth<ApiKeyLocation.cookie, "okoshko_owner">;

model OwnerProfile {
  displayName: string;
  initials: string;
  bio?: string;
}

model NewMeetingType {
  @doc("После обрезки пробелов по краям должно остаться от 1 до 100 символов.")
  title: string;

  @doc("До 1000 символов после обрезки пробелов по краям. Пустое описание опускается.")
  description?: string;

  @minValue(15)
  @maxValue(720)
  @TypeSpec.JsonSchema.multipleOf(15)
  durationMinutes: int32;
}

model MeetingType {
  id: string;

  @minLength(1)
  @maxLength(100)
  title: string;

  @maxLength(1000)
  description?: string;

  durationMinutes: NewMeetingType.durationMinutes;
}

model BookingPage {
  owner: OwnerProfile;
  meetingTypes: MeetingType[];
}

model AvailableDurations {
  @minItems(1)
  @doc("Значения без повторов. Начальный список: 15, 30, 45 и 60 минут.")
  availableDurations: NewMeetingType.durationMinutes[];
}

model MeetingTypeList extends AvailableDurations {
  meetingTypes: MeetingType[];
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

model InvalidInput {
  @statusCode _: 422;
  @body body: ValidationFailure;
}

@tag("Booking")
@route("/api/{slug}")
@get
@doc("Сегменты health и bookings зарезервированы для API.")
op getBookingPage(@path slug: Slug): BookingPage | NotFound;

model SlotDay {
  @pattern("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
  date: string;

  @doc("Свободные старты по возрастанию в RFC 3339 со смещением Москвы. В день без слотов массив пуст.")
  starts: string[];
}

@tag("Booking")
@route("/api/meeting-types/{meetingTypeId}/slots")
@get
@doc("14 календарных дней по возрастанию, начиная с завтра по Europe/Moscow.")
op getSlots(@path meetingTypeId: string): SlotDay[] | NotFound;

model NewBooking {
  @minLength(1)
  meetingTypeId: string;

  @doc("Выбранное начало встречи в формате RFC 3339 из выдачи слотов.")
  startsAt: string;

  @doc("После обрезки пробелов по краям должно остаться от 1 до 100 символов.")
  name: string;

  @doc("Обязательный адрес электронной почты до 254 символов после обрезки пробелов по краям.")
  email: string;
}

model SlotTaken {
  @statusCode _: 409;
  @body body: ValidationFailure;
}

@tag("Booking")
@route("/api/bookings")
@post
op createBooking(@body booking: NewBooking):
  {@statusCode _: 201} | BadRequest | NotFound | SlotTaken | UnsupportedMediaType | InvalidInput;

model UpcomingBooking {
  id: string;
  meetingTypeTitle: string;

  @doc("Начало встречи в формате RFC 3339 со смещением Москвы.")
  startsAt: string;

  name: string;
  email: string;
}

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
  @doc("При создании выберите длительность из текущего списка availableDurations.")
  op createMeetingType(@path slug: Slug, @body meetingType: NewMeetingType):
    {@statusCode _: 201; @body body: MeetingType}
    | BadRequest | Unauthorized | NotFound | UnsupportedMediaType | InvalidInput;

  @route("/bookings")
  @get
  @doc("Предстоящие встречи всех типов, отсортированные по началу.")
  op listBookings(@path slug: Slug): UpcomingBooking[] | Unauthorized | NotFound;

  @route("/available-durations")
  @put
  op updateAvailableDurations(@path slug: Slug, @body settings: AvailableDurations):
    NoContentResponse | BadRequest | Unauthorized | NotFound | UnsupportedMediaType | InvalidInput;
}
