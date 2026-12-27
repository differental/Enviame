async function submitSendLinkForm(event) {
    event.preventDefault();

    const csrfToken = document.getElementById("csrfToken").value;
    const name = document.getElementById("name").value;
    const email = document.getElementById("email").value;
    const recaptchaResponse = grecaptcha.getResponse();

    if (!recaptchaResponse) {
        Swal.fire({
            title: "reCAPTCHA Required",
            text: "Please verify that you are not a robot.",
            icon: "warning",
            confirmButtonText: "OK"
        });
        return;
    }

    if (!name || !email) {
        showSwal("Error", "Name and Email are required!", "error");
        return;
    }

    if (!isValidEmail(email)) {
        showSwal("Error", "Email invalid!", "error");
        return;
    }

    Swal.fire({
        title: null,
        text: null,
        showConfirmButton: false,
        timerProgressBar: true,
        willOpen: () => {
            Swal.showLoading();
        },
        didOpen: async () => {
            try {
                const response = await fetch("/api/resendlink", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: JSON.stringify({ csrf_token: csrfToken, name, email, recaptcha: recaptchaResponse })
                });
                const msg = await response.text();

                if (response.ok) {
                    showSwal("Success!", msg, "success", "/");
                } else {
                    showSwal("Failed", msg, "error", "/", 5000);
                }
            } catch (error) {
                showSwal("Request Failed", "Unknown Error", "error", "/", 5000);
            }
        },
        allowOutsideClick: () => !Swal.isLoading()
    });
}

document.getElementById("sendLinkForm").addEventListener("submit", submitSendLinkForm);
