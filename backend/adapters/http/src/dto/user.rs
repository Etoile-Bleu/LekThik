use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Deserialize, Validate, ToSchema)]
pub struct RegisterUserRequestDto {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 3, max = 32))]
    pub username: String,
    #[validate(length(min = 8))]
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct RegisteredUserResponseDto {
    pub id: Uuid,
    pub email: String,
    pub username: String,
}

#[derive(Serialize, ToSchema)]
pub struct UserResponseDto {
    pub id: Uuid,
    pub email: String,
    pub username: String,
}

#[derive(Serialize, ToSchema)]
pub struct CalendarTokenResponseDto {
    /// The token itself, not a full link: the frontend already knows the API's own address.
    /// `null` when the feed has never been turned on, or has been turned off since.
    pub token: Option<String>,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct LoginUserRequestDto {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 1))]
    pub password: String,
    #[serde(default)]
    #[schema(default = false)]
    pub remember_me: bool,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct VerifyEmailRequestDto {
    #[validate(email)]
    pub email: String,
    #[validate(length(equal = 6))]
    pub code: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct ResendVerificationRequestDto {
    #[validate(email)]
    pub email: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct ForgotPasswordRequestDto {
    #[validate(email)]
    pub email: String,
}

#[derive(Deserialize, Validate, ToSchema)]
pub struct ResetPasswordRequestDto {
    #[validate(email)]
    pub email: String,
    #[validate(length(equal = 6))]
    pub code: String,
    #[validate(length(min = 8))]
    pub password: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteAccountRequestDto {
    pub password: String,
    pub confirmation: String,
    #[serde(default)]
    pub delete_owned_workspaces: bool,
}
