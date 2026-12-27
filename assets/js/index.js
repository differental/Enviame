let apiEmail = null, apiName = null;

async function checkLogin() {
    const { token, source } = getToken();
    if (!token) return;

    const response = await fetch(`/api/login?token=${token}`);
    const data = await response.json();

    if (data.email && data.name) {
        apiEmail = data.email;
        apiName = data.name;

        const nameElement = document.getElementById("name");
        const emailElement = document.getElementById("email");
        nameElement.value = data.name;
        emailElement.value = data.email;
        nameElement.disabled = true;
        emailElement.disabled = true;

        const tokenStatus = document.getElementById("tokenStatus");
        tokenStatus.innerHTML = `Logged in as ${data.name} <img id="verifiedIcon" src="/assets/img/${data.role === 0 ? "tick_gray.svg" : data.role === 1 ? "tick_gold.svg" : "tick_blue.svg"}" width="26" height="26" style="display: inline;">`;
        tokenStatus.style.display = "block";

        document.getElementById("nameFields").style.display = "none";

        const emailCopy = document.getElementById("emailCopy");
        emailCopy.innerText = `A copy of this message will be sent to ${data.email}`;
        emailCopy.style.display = "block";

        if (source === "params") {
            setToken(token);
        }
        if (data.verified === false) {
            // If account was not-verified before, show the "verified" popup
            showSwal("Account Verified!", "Your account has been verified.", "success");
        }
    } else if (source === "params") {
        document.getElementById("tokenStatus").innerText = `Token Invalid: ${token}`;
    }
}

let selectedPriority = "urgent";
const priorityClassMap = {
    standard: "primary",
    urgent: "warning",
    immediate: "danger"
};

document.querySelectorAll(".priority-btn").forEach(button => {
    button.addEventListener("click", () => {
        document.querySelectorAll(".priority-btn").forEach(btn => {
            const p = btn.dataset.value;
            btn.classList.remove("selected", `btn-${priorityClassMap[p]}`);
            btn.classList.add(`btn-outline-${priorityClassMap[p]}`);
        });

        const priority = button.dataset.value;
        button.classList.add("selected", `btn-${priorityClassMap[priority]}`);
        button.classList.remove(`btn-outline-${priorityClassMap[priority]}`);

        selectedPriority = priority;
        document.querySelectorAll(".priority-explanation").forEach(desc => desc.style.display = "none");
        document.getElementById(priority).style.display = "block";
    });
});

const toastr_config_info = {
    positionClass: 'toast-top-right',
    timeOut: 0,
    extendedTimeOut: 0,
    tapToDismiss: false,
    preventDuplicates: true,
    newestOnTop: true,
    showMethod: "show",
    hideMethod: "hide"
};
const toastr_config_success_or_fail = {
    ...toastr_config_info,
    timerProgressBar: true,
    timeOut: 10000,
    extendedTimeOut: 10000
};

async function submitForm(event) {
    event.preventDefault();

    const csrfToken = document.getElementById("csrfToken").value;
    const name = apiName || document.getElementById("name").value.trim();
    const email = apiEmail || document.getElementById("email").value.trim();
    const message = document.getElementById("message").value.trim();
    const { token } = getToken();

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
                const response = await fetch("/api/submit", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: JSON.stringify({ csrf_token: csrfToken, name, email, message, token, priority: selectedPriority })
                });

                if (response.ok) {
                    const { mid, mid_hash } = await response.json();
                    showSwal("Submission Successful!", "Message submitted successfully!", "success");
                    document.getElementById("message").value = "";

                    const toastr_id = toastr.info(
                        `Your message #${mid} has been added to the delivery queue`, 'Delivering...',
                        toastr_config_info
                    );

                    pollMessageStatus(mid, mid_hash, toastr_id);
                } else {
                    const msg = await response.text();
                    showSwal("Submission Failed", msg, "error", "/", 5000);
                }
            } catch (error) {
                showSwal("Request Failed", "Unknown Error", "error", "/", 5000);
            }
        },
        allowOutsideClick: () => !Swal.isLoading()
    });
}

function pollMessageStatus(mid, mid_hash, toastr_id) {
    let sending_toastr_id = null;

    let interval = setInterval(async () => {
        try {
            const response = await fetch(`/api/message?mid=${mid}&mid_hash=${mid_hash}`);
            const data = await response.json();

            if (!data.status) { return; }

            if (data.status === "sending" && sending_toastr_id === null) {
                // Send new toastr
                toastr.clear(toastr_id);
                sending_toastr_id = toastr.info(
                    `Your message #${mid} is being delivered`, 'Delivering...',
                    toastr_config_info
                );
            }
            if (data.status !== "pending" && data.status !== "sending") {
                clearInterval(interval);
                toastr.clear(toastr_id);
                toastr.clear(sending_toastr_id);

                if (data.status === "sent") {
                    toastr.success(
                        `Your message #${mid} has been delivered successfully`, 'Success', 
                        toastr_config_success_or_fail
                    );
                } else if (data.status === "failed") {
                    toastr.error(
                        `Your message #${mid} could not be delivered`, 'Delivery Failed', 
                        toastr_config_success_or_fail
                    );
                } else {
                    toastr.warning(
                        `We could not verify the delivery status of your message #${mid}`, 'Unknown Status', 
                        toastr_config_success_or_fail
                    );
                }
            }
        } catch (error) {
            console.error("Error checking message status:", error);
        }
    }, 1000); // check every 1s
}

async function getCalendarStatus() {
    // datetime must be converted to human-readable format at client-side, 
    //   since we need to follow the user's timezone
    const response = await fetch('/api/calendar');
    const data = await response.json();

    let isBusy = data.is_busy;
    const timestampStr = data.timestamp;

    if (timestampStr === "2099-12-31 23:59") {
        return { isBusy, timeDescription: "at the moment" };
    }
    const utcDate = new Date(timestampStr + 'Z'); // parse as UTC
    const now = new Date();

    const diffMs = utcDate - now;
    const diffMinutes = Math.round(diffMs / (1000 * 60));
    // const diffHours = Math.round(diffMinutes / 60); // unused
    const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));

    let timeDescription;

    if (diffMinutes >= 0 && diffMinutes <= 5) {
        timeDescription = "for the next few minutes";
    } else if (diffMinutes >= -3 && diffMinutes < 0) { // late update
        isBusy = !isBusy;
        timeDescription = "right now";
    } else if (diffMinutes < -3) { // should not happen since updates happen every 2 mins
        timeDescription = "at the moment";
    } else if (diffDays >= 7) { // fallback to original format
        timeDescription = `until ${timestampStr}`;
    } else {
        const localDate = utcDate; // assume already in local time
        const today = now.toDateString();
        const tomorrow = new Date(now);
        tomorrow.setDate(now.getDate() + 1);
        const isToday = localDate.toDateString() === today;
        const isTomorrow = localDate.toDateString() === tomorrow.toDateString();

        const hours = localDate.getHours().toString().padStart(2, '0');
        const minutes = localDate.getMinutes().toString().padStart(2, '0');
        const timeStr = `${hours}:${minutes}`;

        if (isToday) {
            timeDescription = `until ${timeStr} today`;
        } else if (isTomorrow) {
            timeDescription = `until ${timeStr} tomorrow`;
        } else {
            const dayNames = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
            const weekday = dayNames[localDate.getDay()];
            timeDescription = `until ${timeStr} ${weekday}`;
        }
    }

    return { isBusy, timeDescription };
}

async function showCalendarStatus() {
    const { isBusy, timeDescription } = await getCalendarStatus();

    const calendarStatus = document.getElementById("calendarStatus");
    calendarStatus.innerHTML = isBusy ? `I am busy ${timeDescription}<br/>To reach me, send an <font color="orange"><b>Urgent</b></font> message below`
                                : `I am available ${timeDescription}<br/>You should expect a response immediately`;
    calendarStatus.style.display = "block";
}

document.addEventListener("DOMContentLoaded", checkLogin);
document.addEventListener("DOMContentLoaded", showCalendarStatus);
document.getElementById("submitForm").addEventListener("submit", submitForm);
